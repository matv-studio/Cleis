//! An organization in a shared folder (D-78): no server. The folder (SharePoint library synced by
//! the OneDrive app, Google shared drive, NAS share) holds the organization's first state
//! (`genesis.db`) and the operations its members signed (`ops/<signing key>/<number>.json`), each
//! member writing only in their own subfolder, so two computers never write the same file.
//!
//! Each app keeps a copy (`replica`) rebuilt from them in a fixed order (time, signing key,
//! number) through the server's own API (`seamline_server::local`): the same checks of rights, the
//! same results on every copy. The app talks to it as to a server (`seamline_net::Local`).

use crate::folder_store::{LocalStore, Store};
use cleis_core::MemberId;
use seamline_crypto::{SigningKeyPair, VerifyingKey, sha256, verify};
use seamline_net::{Local, LocalApi, Response};
use seamline_server::local::{Answer, Replay};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const OP_DOMAIN: &str = "cleis/folder-op/v1";
/// Marks a folder that holds an organization.
pub const ORG_FILE: &str = "cleis-org.json";
pub const GENESIS: &str = "genesis.db";

const B64: data_encoding::Encoding = data_encoding::BASE64;

/// What `cleis-org.json` says.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrgFile {
    pub id: uuid::Uuid,
    pub name: String,
    pub version: u32,
}

/// One signed operation (an API request).
#[derive(Clone, Debug, Serialize, Deserialize)]
struct OpFile {
    v: u8,
    member: Option<MemberId>,
    device: String,
    seq: u64,
    at: i64,
    seed: String,
    method: String,
    path: String,
    body: String,
    signer: String,
    #[serde(default)]
    sig: String,
}

impl OpFile {
    fn signed(&self) -> Vec<u8> {
        let mut bare = self.clone();
        bare.sig.clear();
        sha256(&serde_json::to_vec(&bare).unwrap_or_default()).to_vec()
    }

    fn key(&self) -> OpKey {
        (self.at, self.signer.clone(), self.seq)
    }

    fn signer_key(&self) -> Option<[u8; 32]> {
        B64.decode(self.signer.as_bytes()).ok()?.try_into().ok()
    }

    fn valid_signature(&self) -> bool {
        let (Some(k), Ok(sig)) = (self.signer_key(), B64.decode(self.sig.as_bytes())) else {
            return false;
        };
        let Ok(sig): Result<[u8; 64], _> = sig.try_into() else {
            return false;
        };
        verify(&VerifyingKey(k), OP_DOMAIN, &self.signed(), &sig).is_ok()
    }
}

/// Order of the operations: time, signing key, number.
type OpKey = (i64, String, u64);

/// Requests that change nothing: answered by the copy, not written to the folder.
const READS: [&str; 6] = [
    "/v1/pull",
    "/v1/log/query",
    "/v1/log/verify",
    "/v1/versions",
    "/v1/invite-info",
    "/v1/me/devices",
];

/// What a shared folder cannot do (no server to send codes, hold sessions).
/// The organization's password or PIN is checked by each app against the digest in the folder
/// (D-98): `/v1/access/check` is a server's.
const NOT_HERE: [&str; 9] = [
    "/v1/challenge",
    "/v1/session",
    "/v1/me/code",
    "/v1/me/code/confirm",
    "/v1/rotate",
    "/v1/restore",
    "/v1/members/sign-out",
    "/v1/me/devices/sign-out",
    "/v1/access/check",
];

pub struct Engine {
    store: Box<dyn Store>,
    label: String,
    replica: PathBuf,
    me: Option<MemberId>,
    device: String,
    signing: SigningKeyPair,
    app: Option<Arc<seamline_server::App>>,
    applied: Vec<OpKey>,
    cache: HashMap<String, Arc<OpFile>>,
}

fn answer(status: u16, error: &str, message: &str) -> Answer {
    Answer {
        status,
        body: serde_json::to_vec(&cleis_core::org::ApiError {
            error: error.into(),
            message: message.into(),
            pin_length: None,
            password: false,
        })
        .unwrap_or_default(),
    }
}

fn hex_key(k: &[u8; 32]) -> String {
    seamline_crypto::hex(k)
}

impl Engine {
    /// A folder of this computer that already holds an organization.
    pub fn open(
        folder: &Path,
        replica: &Path,
        me: Option<MemberId>,
        device: &str,
        signing: SigningKeyPair,
    ) -> Result<Engine, String> {
        Engine::open_store(
            Box::new(LocalStore(folder.to_owned())),
            &folder.display().to_string(),
            replica,
            me,
            device,
            signing,
        )
    }

    /// A folder (of this computer, or on an SSH server) that already holds an organization.
    pub fn open_store(
        mut store: Box<dyn Store>,
        label: &str,
        replica: &Path,
        me: Option<MemberId>,
        device: &str,
        signing: SigningKeyPair,
    ) -> Result<Engine, String> {
        if store.read(ORG_FILE)?.is_none() || store.read(GENESIS)?.is_none() {
            return Err(crate::trf!("No Cleis organization in {}", label));
        }
        let mut e = Engine {
            store,
            label: label.to_owned(),
            replica: replica.to_owned(),
            me,
            device: device.to_owned(),
            signing,
            app: None,
            applied: vec![],
            cache: HashMap::new(),
        };
        e.rebuild()?;
        e.refresh()?;
        Ok(e)
    }

    pub fn org_file(folder: &Path) -> Option<OrgFile> {
        Engine::org_file_in(&mut LocalStore(folder.to_owned()))
    }

    pub fn org_file_in(store: &mut dyn Store) -> Option<OrgFile> {
        serde_json::from_slice(&store.read(ORG_FILE).ok()??).ok()
    }

    /// Creates the organization `org` in `folder` (empty, or new) with its first administrator:
    /// this vault (`name`, keys). Returns the engine, the organization's id and the member.
    pub fn create(
        folder: &Path,
        replica: &Path,
        org: &str,
        name: &str,
        account_public: [u8; 32],
        signing: SigningKeyPair,
        device: &str,
    ) -> Result<(Engine, uuid::Uuid, MemberId), String> {
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        Engine::create_in(
            Box::new(LocalStore(folder.to_owned())),
            &folder.display().to_string(),
            replica,
            org,
            name,
            account_public,
            signing,
            device,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_in(
        mut store: Box<dyn Store>,
        label: &str,
        replica: &Path,
        org: &str,
        name: &str,
        account_public: [u8; 32],
        signing: SigningKeyPair,
        device: &str,
    ) -> Result<(Engine, uuid::Uuid, MemberId), String> {
        if store.read(ORG_FILE)?.is_some() {
            return Err(crate::trf!("{} already holds an organization", label));
        }
        let _ = std::fs::remove_dir_all(replica);
        let code = seamline_server::App::init(replica, org, &[]).map_err(|e| e.to_string())?;
        let app = seamline_server::App::open(replica).map_err(|e| e.to_string())?;
        let inv = cleis_core::org::Invitation::parse(&code).ok_or("no code")?;
        let mut req = cleis_core::org::JoinRequest {
            token: inv.token.to_vec(),
            name: name.into(),
            email: String::new(),
            device: device.into(),
            account_public,
            verify_key: signing.verifying_key().0,
            signature: [0; 64],
            proof: vec![],
        };
        req.signature = signing.sign(cleis_core::org::JOIN_DOMAIN, &req.signed_bytes());
        let seed: [u8; 32] = seamline_crypto::random_bytes().map_err(|e| e.to_string())?;
        let a = seamline_server::local::call(
            &app,
            Replay {
                member: None,
                device: device.into(),
                at: cleis_core::now(),
                seed,
            },
            "POST",
            "/v1/join",
            serde_json::to_vec(&req).map_err(|e| e.to_string())?,
        );
        if a.status != 200 {
            return Err(String::from_utf8_lossy(&a.body).into_owned());
        }
        let reply: cleis_core::org::JoinReply =
            serde_json::from_slice(&a.body).map_err(|e| e.to_string())?;
        // The copy as it is now becomes everyone's start.
        let snap = replica.with_extension("genesis");
        let _ = std::fs::remove_file(&snap);
        {
            let conn = app.db.lock().unwrap_or_else(|e| e.into_inner());
            conn.execute("VACUUM INTO ?1", [snap.to_string_lossy().as_ref()])
                .map_err(|e| e.to_string())?;
        }
        let bytes = std::fs::read(&snap).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&snap);
        store.write(GENESIS, &bytes)?;
        let info = OrgFile {
            id: reply.org.id,
            name: reply.org.name.clone(),
            version: 1,
        };
        store.write(
            ORG_FILE,
            &serde_json::to_vec_pretty(&info).map_err(|e| e.to_string())?,
        )?;
        drop(app);
        let e = Engine::open_store(store, label, replica, Some(reply.member), device, signing)?;
        Ok((e, reply.org.id, reply.member))
    }

    fn my_dir(&self) -> String {
        format!("ops/{}", hex_key(&self.signing.verifying_key().0))
    }

    /// Every operation in the folder, sorted (files being written are skipped till complete).
    /// An error when the folder cannot be listed whole: never a part of it taken for all.
    fn scan(&mut self) -> Result<Vec<Arc<OpFile>>, String> {
        let mut out = vec![];
        for d in self.store.list("ops")? {
            for f in self.store.list(&format!("ops/{d}"))? {
                if !f.ends_with(".json") {
                    continue;
                }
                let rel = format!("ops/{d}/{f}");
                if let Some(op) = self.cache.get(&rel) {
                    out.push(op.clone());
                    continue;
                }
                let Some(op) = self
                    .store
                    .read(&rel)
                    .ok()
                    .flatten()
                    .and_then(|b| serde_json::from_slice::<OpFile>(&b).ok())
                else {
                    continue;
                };
                let op = Arc::new(op);
                self.cache.insert(rel, op.clone());
                out.push(op);
            }
        }
        out.sort_by_key(|o| o.key());
        Ok(out)
    }

    /// The copy from the folder's start, all operations replayed.
    fn rebuild(&mut self) -> Result<(), String> {
        // Read first: a folder that does not answer leaves the copy as it is.
        let genesis = self
            .store
            .read(GENESIS)?
            .ok_or_else(|| crate::trf!("No Cleis organization in {}", self.label))?;
        self.app = None;
        self.applied.clear();
        let _ = std::fs::remove_dir_all(&self.replica);
        std::fs::create_dir_all(&self.replica).map_err(|e| e.to_string())?;
        std::fs::write(self.replica.join(seamline_server::DB_FILE), genesis)
            .map_err(|e| e.to_string())?;
        self.app = Some(seamline_server::App::open(&self.replica).map_err(|e| e.to_string())?);
        Ok(())
    }

    /// Applies what is new in the folder; returns the answers of the operations applied now.
    fn refresh(&mut self) -> Result<Vec<(OpKey, Answer)>, String> {
        let ops = self.scan()?;
        let known = self.applied.len();
        let same = known <= ops.len()
            && self
                .applied
                .iter()
                .zip(&ops)
                .all(|(k, o)| k.0 == o.at && k.2 == o.seq && k.1 == o.signer);
        if self.app.is_none() || !same {
            // An operation arrived late, before others already applied: start again.
            self.rebuild()?;
        }
        let mut answers = vec![];
        for op in &ops[self.applied.len()..] {
            let a = self.apply(op);
            answers.push((op.key(), a));
        }
        self.applied.extend(answers.iter().map(|(k, _)| k.clone()));
        Ok(answers)
    }

    /// Where what this app has read of the copy is noted, beside it.
    fn read_file(&self) -> PathBuf {
        self.replica.with_extension("read.json")
    }

    fn digest(&self, n: usize) -> Option<String> {
        let mut all = String::new();
        for (at, signer, seq) in self.applied.get(..n)? {
            all.push_str(&format!("{at} {signer} {seq}\n"));
        }
        Some(seamline_crypto::hex(&sha256(all.as_bytes())))
    }

    /// 22/12/2026 (audit): the copy numbers its changes as it replays them. An operation that
    /// arrives late moves the numbers of those after it: what this app has read "up to 12" is
    /// then no longer what it was, and the late change would never be given to it. When the
    /// operations it read are not the same any more, it reads from the start.
    fn read_from(&self, body: &[u8]) -> Vec<u8> {
        let Ok(mut p) = serde_json::from_slice::<cleis_core::org::Pull>(body) else {
            return body.to_vec();
        };
        let known: Option<(u64, usize, String)> = std::fs::read(self.read_file())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok());
        let holds = known.is_some_and(|(seq, n, digest)| {
            seq == p.since && self.digest(n).is_some_and(|d| d == digest)
        });
        if p.since == 0 || holds {
            return body.to_vec();
        }
        p.since = 0;
        serde_json::to_vec(&p).unwrap_or_else(|_| body.to_vec())
    }

    fn note_read(&self, a: &Answer) {
        let Ok(c) = serde_json::from_slice::<cleis_core::org::Changes>(&a.body) else {
            return;
        };
        let n = self.applied.len();
        if let Some(d) = self.digest(n)
            && let Ok(b) = serde_json::to_vec(&(c.seq, n, d))
        {
            let _ = crate::remote::write_atomic(&self.read_file(), &b);
        }
    }

    /// One operation, if its signature and its signer hold.
    fn apply(&self, op: &OpFile) -> Answer {
        let Some(app) = &self.app else {
            return answer(500, "server", "no copy");
        };
        if op.v != 1 || !op.valid_signature() {
            return answer(400, "bad_request", "Unsigned operation.");
        }
        let signer = op.signer_key().unwrap_or_default();
        let Ok(body) = B64.decode(op.body.as_bytes()) else {
            return answer(400, "bad_request", "Unreadable operation.");
        };
        let ok = match op.member {
            Some(m) => {
                let conn = app.db.lock().unwrap_or_else(|e| e.into_inner());
                conn.query_row(
                    "SELECT verify_key FROM members WHERE id = ?1",
                    [m.to_string()],
                    |r| r.get::<_, Vec<u8>>(0),
                )
                .is_ok_and(|k| k == signer)
            }
            // A new member: their own keys sign their request.
            None => {
                op.path == "/v1/join"
                    && serde_json::from_slice::<cleis_core::org::JoinRequest>(&body)
                        .is_ok_and(|j| j.verify_key == signer)
            }
        };
        if !ok {
            return answer(403, "forbidden", "Not signed by this member.");
        }
        let seed: [u8; 32] = B64
            .decode(op.seed.as_bytes())
            .ok()
            .and_then(|s| s.try_into().ok())
            .unwrap_or([0; 32]);
        seamline_server::local::call(
            app,
            Replay {
                member: op.member,
                device: op.device.clone(),
                at: op.at,
                seed,
            },
            &op.method,
            &op.path,
            body,
        )
    }

    /// A change: signed into this member's subfolder, then replayed with the others'.
    fn write_op(&mut self, method: &str, path: &str, body: &[u8]) -> Answer {
        // Dated after everything the folder holds now, not after the last look at it.
        if let Err(e) = self.refresh() {
            return answer(500, "folder", &e);
        }
        let dir = self.my_dir();
        // Never a number already taken: that file would be written over, and the change it
        // holds lost for everyone.
        let mine = match self.store.list(&dir) {
            Ok(l) => l,
            Err(e) => return answer(500, "folder", &e),
        };
        let signer = B64.encode(&self.signing.verifying_key().0);
        let seq = mine
            .iter()
            .filter_map(|f| f.strip_suffix(".json").and_then(|s| s.parse::<u64>().ok()))
            .chain(self.applied.iter().filter(|k| k.1 == signer).map(|k| k.2))
            .max()
            .unwrap_or(0)
            + 1;
        let seed: [u8; 32] = seamline_crypto::random_bytes().unwrap_or([0; 32]);
        // After the last operation applied here (another computer's clock may run ahead), so that
        // it comes after what this computer saw.
        let at = cleis_core::now().max(self.applied.last().map_or(0, |k| k.0 + 1));
        let mut op = OpFile {
            v: 1,
            member: if path == "/v1/join" { None } else { self.me },
            device: self.device.clone(),
            seq,
            at,
            seed: B64.encode(&seed),
            method: method.into(),
            path: path.into(),
            body: B64.encode(body),
            signer,
            sig: String::new(),
        };
        op.sig = B64.encode(&self.signing.sign(OP_DOMAIN, &op.signed()));
        let file = format!("{dir}/{seq:010}.json");
        let bytes = serde_json::to_vec(&op).unwrap_or_default();
        if let Err(e) = self.store.write(&file, &bytes) {
            return answer(500, "folder", &e);
        }
        let key = op.key();
        let mine = match self.refresh() {
            Ok(all) => all.into_iter().find(|(k, _)| *k == key).map(|(_, a)| a),
            Err(e) => Some(answer(500, "folder", &e)),
        };
        let a = mine.unwrap_or_else(|| answer(500, "folder", "The change was not applied"));
        if a.status >= 400 {
            // Refused here, so refused on every copy: nothing to keep.
            self.store.remove(&file);
            self.cache.remove(&file);
            self.applied.retain(|k| *k != key);
        }
        a
    }

    pub fn set_member(&mut self, me: MemberId) {
        self.me = Some(me);
    }

    fn handle(&mut self, method: &str, path: &str, body: &[u8]) -> Answer {
        // Deleted by its Super Admin (D-98): only the mark is left in the folder.
        if self.store.read(DELETED).ok().flatten().is_some() {
            return answer(410, "deleted", "This organization was deleted.");
        }
        if NOT_HERE.contains(&path) {
            return answer(400, "folder", "Not with an organization in a shared folder");
        }
        if method == "POST" && !READS.contains(&path) {
            return self.write_op(method, path, body);
        }
        if let Err(e) = self.refresh() {
            return answer(500, "folder", &e);
        }
        let Some(app) = &self.app else {
            return answer(500, "server", "no copy");
        };
        let pull = path == "/v1/pull";
        let body = if pull {
            self.read_from(body)
        } else {
            body.to_vec()
        };
        let seed: [u8; 32] = seamline_crypto::random_bytes().unwrap_or([0; 32]);
        let a = seamline_server::local::call(
            app,
            Replay {
                member: self.me,
                device: self.device.clone(),
                at: cleis_core::now(),
                seed,
            },
            method,
            path,
            body,
        );
        if pull && a.status == 200 {
            self.note_read(&a);
        }
        a
    }
}

/// The mark a deleted organization leaves in its folder (D-98).
const DELETED: &str = "deleted.json";

impl Engine {
    /// The organization was deleted: every operation goes, the mark stays so the other
    /// computers forget it at their next sync.
    fn purge(&mut self) {
        let _ = self.store.write(
            DELETED,
            format!("{{\"deleted\":{}}}", cleis_core::now()).as_bytes(),
        );
        let Ok(dirs) = self.store.list("ops") else {
            return;
        };
        for d in dirs {
            for f in self.store.list(&format!("ops/{d}")).unwrap_or_default() {
                self.store.remove(&format!("ops/{d}/{f}"));
            }
            self.store.remove(&format!("ops/{d}"));
        }
        self.cache.clear();
    }
}

/// After `/v1/org/delete` in a shared folder (D-98).
pub fn mark_deleted(key: &str) {
    if let Ok(open) = OPEN.lock()
        && let Some((_, e)) = open.iter().find(|(k, _)| k == key)
        && let Ok(mut e) = e.0.lock()
    {
        e.purge();
    }
}

/// The engine as the network client's API.
pub struct Shared(pub Mutex<Engine>);

impl Local for Shared {
    fn send(&self, method: &str, path: &str, body: &[u8]) -> Response {
        let a = match self.0.lock() {
            Ok(mut e) => e.handle(method, path, body),
            Err(_) => answer(500, "server", "busy"),
        };
        Response {
            status: a.status,
            body: a.body,
            cert: [0; 32],
            etag: None,
        }
    }
}

static OPEN: Mutex<Vec<(String, Arc<Shared>)>> = Mutex::new(Vec::new());

/// The engine of the organization `key` (opened once per run).
pub fn api_of(key: &str) -> Option<LocalApi> {
    let open = OPEN.lock().ok()?;
    open.iter()
        .find(|(k, _)| k == key)
        .map(|(_, e)| LocalApi(e.clone() as Arc<dyn Local>))
}

pub fn register(key: &str, engine: Engine) -> LocalApi {
    let shared = Arc::new(Shared(Mutex::new(engine)));
    if let Ok(mut open) = OPEN.lock() {
        open.retain(|(k, _)| k != key);
        open.push((key.to_owned(), shared.clone()));
    }
    LocalApi(shared as Arc<dyn Local>)
}

/// The member this computer is, once joined.
pub fn set_member(key: &str, member: MemberId) {
    if let Ok(open) = OPEN.lock()
        && let Some((_, e)) = open.iter().find(|(k, _)| k == key)
        && let Ok(mut e) = e.0.lock()
    {
        e.set_member(member);
    }
}

pub fn forget(key: &str) {
    if let Ok(mut open) = OPEN.lock() {
        open.retain(|(k, _)| k != key);
    }
}

/// The invitation's secret parts (D-78): the code stays with the inviting app.
pub fn new_invite_secret() -> Result<([u8; 10], cleis_core::org::InviteSecret), String> {
    let token: [u8; 10] = seamline_crypto::random_bytes().map_err(|e| e.to_string())?;
    let secret = cleis_core::org::InviteSecret {
        token_hash: sha256(&token),
        proof_key: seamline_server::local::invite_proof(&token)
            .verifying_key()
            .0,
    };
    Ok((token, secret))
}

/// A join request proven by the code (no code in it).
pub fn proven_join(
    code: &str,
    name: &str,
    email: &str,
    device: &str,
    account_public: [u8; 32],
    signing: &SigningKeyPair,
) -> Result<cleis_core::org::JoinRequest, String> {
    let inv = cleis_core::org::Invitation::parse(code).ok_or("Invitation code incomplete")?;
    let mut req = cleis_core::org::JoinRequest {
        token: vec![],
        name: name.trim().into(),
        email: email.trim().into(),
        device: device.into(),
        account_public,
        verify_key: signing.verifying_key().0,
        signature: [0; 64],
        proof: vec![],
    };
    req.signature = signing.sign(cleis_core::org::JOIN_DOMAIN, &req.signed_bytes());
    req.proof = seamline_server::local::invite_proof(&inv.token)
        .sign(seamline_server::local::INVITE_PROOF_DOMAIN, &account_public)
        .to_vec();
    Ok(req)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cleis_core::org::*;
    use seamline_net::{Client, Trust};

    fn client(api: LocalApi) -> Client {
        let mut c = Client::new("folder", Trust::Pinned(vec![]));
        c.local = Some(api);
        c.token = Some("local".into());
        c
    }

    /// Lea creates the organization in a folder, invites Hugo; Hugo's app (its own copy of the
    /// same folder) joins with the code; both copies agree; a change Hugo has no right to make
    /// is refused; Lea removes Hugo, and his copy says so.
    #[test]
    fn two_computers_one_folder() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("SharePoint/Example Studio");
        let lea_sign = SigningKeyPair::generate().unwrap();
        let lea_acc = seamline_crypto::KeyPair::generate().unwrap();
        let (lea_engine, org, lea) = Engine::create(
            &folder,
            &dir.path().join("lea-replica"),
            "Example Studio",
            "Lea Martin",
            lea_acc.public().0,
            SigningKeyPair::from_secret_bytes(*lea_sign.secret_bytes()),
            "PC-LEA",
        )
        .unwrap();
        assert_eq!(Engine::org_file(&folder).unwrap().id, org);
        let lea_c = client(register("lea", lea_engine));
        let st: State = lea_c.get("/v1/state").unwrap();
        assert_eq!(st.me.id, lea);
        assert_eq!(st.me.role, SUPER_ADMIN);

        let space = cleis_core::SpaceId::new();
        let _: serde_json::Value = lea_c
            .call(
                "/v1/spaces",
                &NewSpace {
                    id: space,
                    sealed: vec![1, 2, 3],
                    mode: SpaceMode::Standard,
                    reserved: false,
                    wrapped: vec![4, 5, 6],
                    org_wrapped: Some(vec![7]),
                    recovery_wrapped: None,
                    only: None,
                },
            )
            .unwrap();

        let (token, secret) = new_invite_secret().unwrap();
        let reply: InviteReply = lea_c
            .call(
                "/v1/invites",
                &NewInvite {
                    name: "Hugo Bernard".into(),
                    email: "hugo@example-studio.com".into(),
                    role: "member".into(),
                    spaces: vec![space],
                    address: String::new(),
                    secret: Some(secret),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(reply.code.is_empty(), "the code is never made by a replay");
        let code = seamline_server::code_for(token, &[0; 32]);
        // The operations in the folder hold no code.
        let all: String = walk(&folder.join("ops"));
        assert!(!all.contains(&code));

        let hugo_sign = SigningKeyPair::generate().unwrap();
        let hugo_acc = seamline_crypto::KeyPair::generate().unwrap();
        let hugo_engine = Engine::open(
            &folder,
            &dir.path().join("hugo-replica"),
            None,
            "LAPTOP-HUGO",
            SigningKeyPair::from_secret_bytes(*hugo_sign.secret_bytes()),
        )
        .unwrap();
        let hugo_c = client(register("hugo", hugo_engine));
        let req = proven_join(
            &code,
            "",
            "",
            "LAPTOP-HUGO",
            hugo_acc.public().0,
            &hugo_sign,
        )
        .unwrap();
        let joined: JoinReply = hugo_c.call("/v1/join", &req).unwrap();
        {
            let open = OPEN.lock().unwrap();
            let (_, e) = open.iter().find(|(k, _)| k == "hugo").unwrap();
            e.0.lock().unwrap().set_member(joined.member);
        }
        let hs: State = hugo_c.get("/v1/state").unwrap();
        assert_eq!(hs.me.name, "Hugo Bernard");
        // Lea's copy sees him at its next read.
        let ls: State = lea_c.get("/v1/state").unwrap();
        assert!(ls.members.iter().any(|m| m.id == joined.member));

        // Not his right: refused, and nothing left in the folder.
        let mut p = hs.policy.clone();
        p.min_length = 8;
        let r: Result<Policy, _> = hugo_c.call("/v1/policy", &p);
        assert_eq!(r.unwrap_err().code(), Some("forbidden"));

        // 22/12/2026 (audit): Hugo's change comes late in Lea's folder, dated before hers
        // already read: she still receives it.
        let g: PushReply = lea_c
            .call(
                "/v1/grants",
                &Grants {
                    wraps: vec![Wrap {
                        space,
                        member: joined.member,
                        wrapped: vec![1],
                        key: None,
                    }],
                },
            )
            .unwrap();
        assert!(g.refused.is_empty(), "{g:?}");
        let put = |c: &Client, id: &str, changed: i64| {
            let r: PushReply = c
                .call(
                    "/v1/push",
                    &Changes {
                        rows: vec![Row {
                            kind: "entry".into(),
                            id: id.into(),
                            space,
                            sealed: vec![9],
                            rev: 1,
                            updated: 1,
                            deleted: None,
                            changed,
                            key_gen: 1,
                        }],
                        ..Default::default()
                    },
                )
                .unwrap();
            assert!(r.refused.is_empty(), "{r:?}");
        };
        let pull = |c: &Client, since: u64| -> Changes {
            c.call(
                "/v1/pull",
                &Pull {
                    since,
                    ..Default::default()
                },
            )
            .unwrap()
        };
        put(&hugo_c, "11111111-1111-4111-8111-111111111111", 10);
        let ops = folder
            .join("ops")
            .join(hex_key(&hugo_sign.verifying_key().0));
        let away = dir.path().join("late");
        std::fs::rename(&ops, &away).unwrap();
        // (Lea's copy never saw Hugo join either: she starts again from what is there.)
        std::fs::create_dir_all(&ops).unwrap();
        let first = "0000000001.json";
        std::fs::copy(away.join(first), ops.join(first)).unwrap();
        for (n, id) in [
            (20, "22222222-2222-4222-8222-222222222222"),
            (30, "33333333-3333-4333-8333-333333333333"),
        ] {
            put(&lea_c, id, n);
        }
        let seen = pull(&lea_c, 0);
        assert_eq!(seen.rows.len(), 2);
        std::fs::remove_dir_all(&ops).unwrap();
        std::fs::rename(&away, &ops).unwrap();
        let next = pull(&lea_c, seen.seq);
        assert!(
            next.rows.iter().any(|r| r.id.starts_with("1111")),
            "the late change came: {next:?}"
        );
        assert!(pull(&lea_c, next.seq).rows.is_empty());
        // The folder does not answer (a NAS away): an error, then all as before.
        let gone = folder.with_extension("gone");
        std::fs::rename(&folder, &gone).unwrap();
        assert!(lea_c.get::<State>("/v1/state").is_err());
        assert!(!folder.exists());
        std::fs::rename(&gone, &folder).unwrap();
        let ls: State = lea_c.get("/v1/state").unwrap();
        assert!(ls.members.iter().any(|m| m.id == joined.member));

        // Removed by Lea: his copy refuses him.
        let _: PushReply = lea_c
            .call(
                "/v1/members/revoke",
                &IdOnly {
                    id: joined.member.0,
                },
            )
            .unwrap();
        let r: Result<State, _> = hugo_c.get("/v1/state");
        assert_eq!(r.unwrap_err().code(), Some("revoked"));
        forget("lea");
        forget("hugo");
    }

    fn walk(p: &Path) -> String {
        let mut s = String::new();
        if let Ok(r) = std::fs::read_dir(p) {
            for e in r.flatten() {
                if e.path().is_dir() {
                    s.push_str(&walk(&e.path()));
                } else if let Ok(t) = std::fs::read_to_string(e.path()) {
                    s.push_str(&t);
                }
            }
        }
        s
    }
}
