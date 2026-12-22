//! A phone added from a computer of the vault (D-292, mockup 85a). The computer shows a code (16
//! letters and digits, or its QR) good for 5 minutes and one phone; the phone finds the
//! computer on the same network by the computer's beacons, both prove they know the code (a key
//! derived from it by Argon2id seals every message), both show three words drawn from what they
//! exchanged, and once the computer approves, the vault goes over sealed to a key the phone made
//! for itself (X25519, `seal_to`), with the key that opens it on the phone and where it is
//! kept. All the cryptography is Seamline's (`seamline-crypto`).

use crate::DriveFolder;
use crate::cloud::Cloud;
use data_encoding::{BASE64, HEXLOWER};
use seamline_crypto::{KdfParams, KeyPair, PublicKey, SymmetricKey};
use serde::{Deserialize, Serialize};
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

/// Where the computer's beacons go and where the phone listens for them.
pub const BEACON_PORT: u16 = 47633;
/// How long a code is good for.
pub const LIFETIME: Duration = Duration::from_secs(300);
/// A vault with its files can be large; anything bigger is refused.
const MAX_FRAME: usize = 1 << 30;
/// Every other message: nothing larger is given room for before the other side has proved that
/// it knows the code.
const MAX_MESSAGE: usize = 64 << 10;
/// Wrong codes tried against one computer before it stops listening.
const MAX_TRIES: u32 = 20;
/// Crockford's base32: no I, L, O, U (read as 1, 1, 0 when typed).
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const BEACON: &str = "cleis-pair/v1";
const SCHEME: &str = "cleis-pair:v1?";

/// The code shown by the computer: 80 random bits.
#[derive(Clone, PartialEq, Eq)]
pub struct Code([u8; 10]);

impl std::fmt::Debug for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Code(…)")
    }
}

impl Code {
    pub fn new() -> Result<Self, String> {
        seamline_crypto::random_bytes()
            .map(Self)
            .map_err(|e| e.to_string())
    }

    /// The 16 characters, without dashes.
    pub fn plain(&self) -> String {
        let mut bits: u128 = 0;
        for b in self.0 {
            bits = (bits << 8) | u128::from(b);
        }
        (0..16)
            .rev()
            .map(|i| ALPHABET[((bits >> (i * 5)) & 31) as usize] as char)
            .collect()
    }

    /// As shown: `WQ7R-M4KX-2JHT-9PZD`.
    pub fn text(&self) -> String {
        let p = self.plain();
        format!("{}-{}-{}-{}", &p[..4], &p[4..8], &p[8..12], &p[12..])
    }

    /// A code typed: dashes and spaces ignored, any case, O read as 0 and I, L as 1.
    pub fn parse(s: &str) -> Option<Self> {
        let mut bits: u128 = 0;
        let mut n = 0;
        for c in s.chars() {
            let c = match c.to_ascii_uppercase() {
                '-' | ' ' => continue,
                'O' => '0',
                'I' | 'L' => '1',
                c => c,
            };
            let v = ALPHABET.iter().position(|&a| a as char == c)?;
            bits = (bits << 5) | v as u128;
            n += 1;
        }
        if n != 16 {
            return None;
        }
        let mut out = [0u8; 10];
        for (i, b) in out.iter_mut().enumerate() {
            *b = (bits >> ((9 - i) * 8)) as u8;
        }
        Some(Self(out))
    }

    /// Characters typed so far, shown as the code is (`WQ7R-M4KX-2J`), at most 16.
    pub fn typed(s: &str) -> String {
        let p: String = s
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_uppercase())
            .take(16)
            .collect();
        p.as_bytes()
            .chunks(4)
            .map(|c| String::from_utf8_lossy(c).into_owned())
            .collect::<Vec<_>>()
            .join("-")
    }
}

/// What the QR holds: the computer's address and the code.
pub fn payload(at: SocketAddr, code: &Code) -> String {
    format!("{SCHEME}h={at}&k={}", code.plain())
}

/// A QR read, or a code typed: the computer's address when the QR gave it.
pub fn parse_scanned(s: &str) -> Option<(Option<SocketAddr>, Code)> {
    let s = s.trim();
    let Some(q) = s.strip_prefix(SCHEME) else {
        return Code::parse(s).map(|c| (None, c));
    };
    let (mut at, mut code) = (None, None);
    for kv in q.split('&') {
        match kv.split_once('=') {
            Some(("h", v)) => at = v.parse().ok(),
            Some(("k", v)) => code = Code::parse(v),
            _ => {}
        }
    }
    code.map(|c| (at, c))
}

/// The pairing QR in a camera frame (D-294): the frame's brightness (Y plane), `stride` bytes a
/// row. Only a text `parse_scanned` accepts is returned, so another QR in view is ignored.
pub fn read_qr(gray: &[u8], width: usize, height: usize, stride: usize) -> Option<String> {
    read_qr_with(gray, width, height, stride, |t| parse_scanned(t).is_some())
}

/// A QR in a camera frame whose text `accept` takes (an item's `otpauth://` key, D-295).
pub fn read_qr_with(
    gray: &[u8],
    width: usize,
    height: usize,
    stride: usize,
    accept: impl Fn(&str) -> bool,
) -> Option<String> {
    if width == 0 || height == 0 || stride < width || gray.len() < stride * (height - 1) + width {
        return None;
    }
    let mut img =
        rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| gray[y * stride + x]);
    img.detect_grids()
        .into_iter()
        .filter_map(|g| g.decode().ok().map(|(_, text)| text))
        .find(|t| accept(t))
}

/// The id the beacons carry: names the code without giving it away.
pub fn lookup_id(code: &Code) -> String {
    let mut m = b"cleis/pair/v1/id".to_vec();
    m.extend_from_slice(code.plain().as_bytes());
    HEXLOWER.encode(&seamline_crypto::sha256(&m)[..8])
}

/// The key every message is sealed with: Argon2id of the code (OWASP's floor: the code has 80
/// random bits and lives 5 minutes), then HKDF, as a vault's master key.
fn channel_key(code: &Code) -> Result<SymmetricKey, String> {
    let digest = seamline_crypto::sha256(b"cleis/pair/v1/salt");
    let mut salt = [0u8; 16];
    salt.copy_from_slice(&digest[..16]);
    let params = KdfParams {
        memory_kib: KdfParams::FLOOR_MEMORY_KIB,
        iterations: KdfParams::FLOOR_ITERATIONS,
        parallelism: 1,
    };
    seamline_crypto::derive_master_key(&code.plain(), &salt, params)
        .map(|k| k.encryption)
        .map_err(|e| e.to_string())
}

/// What both sides exchanged, hashed: the three words, and the context the vault is sealed in.
fn transcript(code: &Code, phone: &PublicKey, nonce_p: &[u8], nonce_d: &[u8]) -> [u8; 32] {
    let mut m = b"cleis/pair/v1/transcript".to_vec();
    m.extend_from_slice(code.plain().as_bytes());
    m.extend_from_slice(&phone.0);
    m.extend_from_slice(nonce_p);
    m.extend_from_slice(nonce_d);
    seamline_crypto::sha256(&m)
}

/// Three words from the exchange, the same on both screens (never translated: the phone and
/// the computer may not speak the same language).
pub fn words_of(t: &[u8; 32]) -> [&'static str; 3] {
    [
        WORDS[usize::from(t[0])],
        WORDS[usize::from(t[1])],
        WORDS[usize::from(t[2])],
    ]
}

/// The phone as it introduces itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Phone {
    /// `Pixel 8`.
    pub name: String,
    /// `Android`, `iOS`.
    pub os: String,
    /// Its id in the vault's devices.
    pub device: String,
}

#[derive(Serialize, Deserialize)]
struct Hello {
    phone: Phone,
    public: String,
    nonce: String,
}

#[derive(Serialize, Deserialize)]
struct Welcome {
    computer: String,
    nonce: String,
}

#[derive(Serialize, Deserialize)]
struct Answer {
    approved: bool,
}

/// Where the vault is kept (OneDrive, Google Drive), for the phone to sync with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GiftPlace {
    pub cloud: Cloud,
    pub api: String,
    pub account: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<DriveFolder>,
    pub file: String,
}

/// The place's sign-in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GiftSecret {
    pub token: String,
    pub refresh: String,
    pub expires: i64,
}

/// What the computer gives the phone: the vault's file (sealed as on every computer), a key of
/// the phone's own with what it opens (`Vault::seal_for_device`), and where the vault is kept.
#[derive(Clone)]
pub struct Gift {
    pub vault: Vec<u8>,
    pub key: Zeroizing<[u8; 32]>,
    pub sealed: Vec<u8>,
    /// The vault has a password (the phone can be opened with it).
    pub password: bool,
    pub place: Option<GiftPlace>,
    pub secret: Option<GiftSecret>,
}

#[derive(Serialize, Deserialize)]
struct GiftHead {
    key: String,
    sealed: String,
    password: bool,
    place: Option<GiftPlace>,
    secret: Option<GiftSecret>,
}

impl Gift {
    fn encode(&self) -> Result<Zeroizing<Vec<u8>>, String> {
        let head = serde_json::to_vec(&GiftHead {
            key: HEXLOWER.encode(&*self.key),
            sealed: BASE64.encode(&self.sealed),
            password: self.password,
            place: self.place.clone(),
            secret: self.secret.clone(),
        })
        .map_err(|e| e.to_string())?;
        let head = Zeroizing::new(head);
        let len = u32::try_from(head.len()).map_err(|_| "too large")?;
        let mut out = Zeroizing::new(Vec::with_capacity(4 + head.len() + self.vault.len()));
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&head);
        out.extend_from_slice(&self.vault);
        Ok(out)
    }

    fn decode(b: &[u8]) -> Result<Self, String> {
        let bad = || "The computer sent something unreadable".to_string();
        let len = b
            .get(..4)
            .map(|l| u32::from_be_bytes([l[0], l[1], l[2], l[3]]) as usize)
            .ok_or_else(bad)?;
        let head = b.get(4..4 + len).ok_or_else(bad)?;
        let h: GiftHead = serde_json::from_slice(head).map_err(|_| bad())?;
        let key: [u8; 32] = HEXLOWER
            .decode(h.key.as_bytes())
            .ok()
            .and_then(|k| k.try_into().ok())
            .ok_or_else(bad)?;
        Ok(Self {
            vault: b[4 + len..].to_vec(),
            key: Zeroizing::new(key),
            sealed: BASE64.decode(h.sealed.as_bytes()).map_err(|_| bad())?,
            password: h.password,
            place: h.place,
            secret: h.secret,
        })
    }
}

fn write_frame(s: &mut TcpStream, b: &[u8]) -> Result<(), String> {
    let len = u32::try_from(b.len()).map_err(|_| "too large")?;
    s.write_all(&len.to_be_bytes())
        .and_then(|_| s.write_all(b))
        .and_then(|_| s.flush())
        .map_err(|e| e.to_string())
}

/// One frame, waiting through the socket's read timeouts until `until`, or until `stop`.
fn read_frame(
    s: &mut TcpStream,
    until: Instant,
    stop: Option<&AtomicBool>,
    max: usize,
) -> Result<Vec<u8>, String> {
    let mut head = [0u8; 4];
    fill(s, &mut head, until, stop)?;
    let len = u32::from_be_bytes(head) as usize;
    if len > max {
        return Err("too large".into());
    }
    let mut body = vec![0u8; len];
    fill(s, &mut body, until, stop)?;
    Ok(body)
}

fn fill(
    s: &mut TcpStream,
    buf: &mut [u8],
    until: Instant,
    stop: Option<&AtomicBool>,
) -> Result<(), String> {
    let mut at = 0;
    while at < buf.len() {
        if stop.is_some_and(|s| s.load(Ordering::Relaxed)) {
            return Err("Cancelled".into());
        }
        match s.read(&mut buf[at..]) {
            Ok(0) => return Err("The other side went away".into()),
            Ok(n) => at += n,
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                if Instant::now() >= until {
                    return Err("No answer".into());
                }
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(())
}

fn seal_json<T: Serialize>(key: &SymmetricKey, aad: &[u8], v: &T) -> Result<Vec<u8>, String> {
    let plain = Zeroizing::new(serde_json::to_vec(v).map_err(|e| e.to_string())?);
    seamline_crypto::seal(key, aad, &plain).map_err(|e| e.to_string())
}

fn open_json<T: for<'de> Deserialize<'de>>(key: &SymmetricKey, aad: &[u8], b: &[u8]) -> Option<T> {
    let plain = Zeroizing::new(seamline_crypto::open(key, aad, b).ok()?);
    serde_json::from_slice(&plain).ok()
}

fn nonce() -> Result<[u8; 16], String> {
    seamline_crypto::random_bytes().map_err(|e| e.to_string())
}

fn gift_context(t: &[u8; 32]) -> Vec<u8> {
    let mut c = b"cleis/pair/v1/gift".to_vec();
    c.extend_from_slice(t);
    c
}

/// This computer's address on the local network (no packet sent: the system only picks the
/// interface it would use).
pub fn local_ip() -> IpAddr {
    UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("192.0.2.1:9")?;
            s.local_addr()
        })
        .map(|a| a.ip())
        .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST))
}

/// The computer's side: listens for one phone while the code lasts.
pub struct Host {
    listener: TcpListener,
    code: Code,
    key: SymmetricKey,
    id: String,
    beacon: Option<UdpSocket>,
    beacon_to: SocketAddr,
    since: Instant,
    tries: u32,
    taken: bool,
}

impl Host {
    /// Listening on a free port; beacons to the network's broadcast address (`beacon_to` in
    /// the tests).
    pub fn open(code: Code, beacon_to: Option<SocketAddr>) -> Result<Self, String> {
        let listener = TcpListener::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let beacon = UdpSocket::bind("0.0.0.0:0")
            .and_then(|s| s.set_broadcast(true).map(|_| s))
            .ok();
        Ok(Self {
            listener,
            key: channel_key(&code)?,
            id: lookup_id(&code),
            code,
            beacon,
            beacon_to: beacon_to
                .unwrap_or_else(|| SocketAddr::from((Ipv4Addr::BROADCAST, BEACON_PORT))),
            since: Instant::now(),
            tries: 0,
            taken: false,
        })
    }

    pub fn code(&self) -> &Code {
        &self.code
    }

    pub fn port(&self) -> u16 {
        self.listener.local_addr().map(|a| a.port()).unwrap_or(0)
    }

    /// Where the phone reaches this computer (what the QR says).
    pub fn address(&self) -> SocketAddr {
        SocketAddr::new(local_ip(), self.port())
    }

    /// Time left for the code.
    pub fn left(&self) -> Duration {
        LIFETIME.saturating_sub(self.since.elapsed())
    }

    /// One beacon (once a second while the dialog is open).
    pub fn beacon(&self) {
        if let Some(b) = &self.beacon {
            let _ = b.send_to(
                format!("{BEACON} {} {}", self.id, self.port()).as_bytes(),
                self.beacon_to,
            );
        }
    }

    /// A phone that came and knows the code (`None`: nobody yet, or a wrong code). Blocks at
    /// most a few seconds, only once a phone is connected.
    pub fn poll(&mut self, computer: &str) -> Result<Option<Asking>, String> {
        if self.left().is_zero() {
            return Err("The code expired".into());
        }
        let (mut stream, _) = match self.listener.accept() {
            Ok(c) => c,
            Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(None),
            Err(e) => return Err(e.to_string()),
        };
        if self.taken {
            return Ok(None);
        }
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
        let until = Instant::now() + Duration::from_secs(10);
        let hello: Option<Hello> = read_frame(&mut stream, until, None, MAX_MESSAGE)
            .ok()
            .and_then(|b| open_json(&self.key, b"cleis/pair/v1/hello", &b));
        let Some(hello) = hello else {
            self.tries += 1;
            if self.tries >= MAX_TRIES {
                return Err("Too many wrong codes".into());
            }
            return Ok(None);
        };
        let public: [u8; 32] = BASE64
            .decode(hello.public.as_bytes())
            .ok()
            .and_then(|k| k.try_into().ok())
            .ok_or("unreadable phone key")?;
        let nonce_p = BASE64
            .decode(hello.nonce.as_bytes())
            .map_err(|e| e.to_string())?;
        let nonce_d = nonce()?;
        let welcome = Welcome {
            computer: computer.to_owned(),
            nonce: BASE64.encode(&nonce_d),
        };
        write_frame(
            &mut stream,
            &seal_json(&self.key, b"cleis/pair/v1/welcome", &welcome)?,
        )?;
        let public = PublicKey(public);
        let t = transcript(&self.code, &public, &nonce_p, &nonce_d);
        self.taken = true;
        Ok(Some(Asking {
            stream,
            phone: hello.phone,
            public,
            transcript: t,
            words: words_of(&t),
            key: self.key.clone(),
        }))
    }
}

/// A phone that knows the code, waiting for Approve.
pub struct Asking {
    stream: TcpStream,
    pub phone: Phone,
    public: PublicKey,
    transcript: [u8; 32],
    pub words: [&'static str; 3],
    key: SymmetricKey,
}

impl Asking {
    /// The phone cancelled (or went away).
    pub fn gone(&self) -> bool {
        let _ = self.stream.set_nonblocking(true);
        let mut b = [0u8; 1];
        let gone = match self.stream.peek(&mut b) {
            Ok(0) => true,
            Ok(_) => false,
            Err(e) => e.kind() != ErrorKind::WouldBlock,
        };
        let _ = self.stream.set_nonblocking(false);
        gone
    }

    /// Approve: the vault sent sealed to the phone's key; returns once the phone has it.
    pub fn approve(mut self, gift: &Gift) -> Result<(), String> {
        let answer = seal_json(
            &self.key,
            b"cleis/pair/v1/answer",
            &Answer { approved: true },
        )?;
        write_frame(&mut self.stream, &answer)?;
        let plain = gift.encode()?;
        let sealed =
            seamline_crypto::seal_to(&self.public, &gift_context(&self.transcript), &plain)
                .map_err(|e| e.to_string())?;
        write_frame(&mut self.stream, &sealed)?;
        let until = Instant::now() + Duration::from_secs(120);
        let done = read_frame(&mut self.stream, until, None, MAX_MESSAGE)?;
        seamline_crypto::open(&self.key, b"cleis/pair/v1/done", &done)
            .map(|_| ())
            .map_err(|_| "The phone did not confirm".to_string())
    }

    pub fn refuse(mut self) {
        if let Ok(b) = seal_json(
            &self.key,
            b"cleis/pair/v1/answer",
            &Answer { approved: false },
        ) {
            let _ = write_frame(&mut self.stream, &b);
        }
    }
}

/// The phone's side: listens for the beacon of the computer showing `code`.
pub fn find(
    code: &Code,
    port: u16,
    wait: Duration,
    stop: &AtomicBool,
) -> Result<SocketAddr, String> {
    let socket = UdpSocket::bind(("0.0.0.0", port)).map_err(|e| e.to_string())?;
    socket
        .set_read_timeout(Some(Duration::from_millis(300)))
        .map_err(|e| e.to_string())?;
    let id = lookup_id(code);
    let until = Instant::now() + wait;
    let mut buf = [0u8; 256];
    while Instant::now() < until {
        if stop.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        let Ok((n, from)) = socket.recv_from(&mut buf) else {
            continue;
        };
        let text = String::from_utf8_lossy(&buf[..n]);
        let mut parts = text.split(' ');
        if parts.next() == Some(BEACON)
            && parts.next() == Some(id.as_str())
            && let Some(p) = parts.next().and_then(|p| p.parse::<u16>().ok())
        {
            return Ok(SocketAddr::new(from.ip(), p));
        }
    }
    Err("No computer found on this network".into())
}

/// Connected to the computer, both knowing the code: the words shown, Approve awaited.
pub struct Joining {
    stream: TcpStream,
    key: SymmetricKey,
    own: KeyPair,
    transcript: [u8; 32],
    pub words: [&'static str; 3],
    /// The computer's name (`Studio PC`).
    pub computer: String,
}

/// Introduces the phone to the computer at `at`.
pub fn join(at: SocketAddr, code: &Code, phone: &Phone) -> Result<Joining, String> {
    let key = channel_key(code)?;
    let mut stream =
        TcpStream::connect_timeout(&at, Duration::from_secs(10)).map_err(|e| e.to_string())?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let own = KeyPair::generate().map_err(|e| e.to_string())?;
    let nonce_p = nonce()?;
    let hello = Hello {
        phone: phone.clone(),
        public: BASE64.encode(&own.public().0),
        nonce: BASE64.encode(&nonce_p),
    };
    write_frame(
        &mut stream,
        &seal_json(&key, b"cleis/pair/v1/hello", &hello)?,
    )?;
    let until = Instant::now() + Duration::from_secs(20);
    let w: Welcome = read_frame(&mut stream, until, None, MAX_MESSAGE)
        .ok()
        .and_then(|b| open_json(&key, b"cleis/pair/v1/welcome", &b))
        .ok_or("This code does not match")?;
    let nonce_d = BASE64
        .decode(w.nonce.as_bytes())
        .map_err(|e| e.to_string())?;
    let t = transcript(code, &own.public(), &nonce_p, &nonce_d);
    Ok(Joining {
        stream,
        key,
        own,
        transcript: t,
        words: words_of(&t),
        computer: w.computer,
    })
}

impl Joining {
    /// Waits for the computer's answer: the vault (`None`: refused).
    pub fn receive(mut self, stop: &AtomicBool) -> Result<Option<Gift>, String> {
        let until = Instant::now() + LIFETIME;
        let b = read_frame(&mut self.stream, until, Some(stop), MAX_MESSAGE)?;
        let a: Answer = open_json(&self.key, b"cleis/pair/v1/answer", &b)
            .ok_or("The computer sent something unreadable")?;
        if !a.approved {
            return Ok(None);
        }
        let until = Instant::now() + Duration::from_secs(600);
        let b = read_frame(&mut self.stream, until, Some(stop), MAX_FRAME)?;
        let plain = seamline_crypto::open_from(&self.own, &gift_context(&self.transcript), &b)
            .map_err(|_| "The computer sent something unreadable".to_string())?;
        let gift = Gift::decode(&plain)?;
        let done = seamline_crypto::seal(&self.key, b"cleis/pair/v1/done", b"{}")
            .map_err(|e| e.to_string())?;
        write_frame(&mut self.stream, &done)?;
        Ok(Some(gift))
    }
}

pub const WORDS: [&str; 256] = [
    "apple", "arch", "arena", "atom", "autumn", "bacon", "badge", "bake", "bamboo", "banjo",
    "barn", "basil", "beach", "beam", "bean", "bear", "bell", "belt", "bench", "berry", "bike",
    "bird", "blade", "blue", "boat", "bolt", "bone", "book", "boot", "bottle", "brave", "bread",
    "brick", "bridge", "brook", "brush", "bubble", "bucket", "cabin", "cable", "cactus", "cake",
    "camel", "camp", "candle", "canoe", "canyon", "cargo", "carpet", "carrot", "castle", "cedar",
    "chalk", "cheese", "cherry", "chess", "cider", "circle", "city", "clay", "cliff", "clock",
    "cloud", "clover", "coast", "cobalt", "cocoa", "coffee", "comet", "coral", "corn", "cotton",
    "cradle", "crane", "creek", "crown", "cube", "dance", "delta", "denim", "desert", "donkey",
    "door", "dragon", "dream", "drum", "duck", "dune", "eagle", "echo", "elbow", "ember", "engine",
    "falcon", "farm", "fern", "ferry", "fiber", "field", "finch", "fire", "flag", "flute",
    "forest", "fossil", "frost", "fruit", "garden", "garlic", "gate", "gecko", "giant", "ginger",
    "glass", "globe", "glove", "goat", "gold", "grape", "gravel", "guitar", "hammer", "harbor",
    "hazel", "heart", "helmet", "hill", "honey", "horse", "igloo", "indigo", "iris", "island",
    "ivory", "jacket", "jade", "jaguar", "jelly", "jungle", "kayak", "kettle", "kite", "kiwi",
    "koala", "ladder", "lake", "lamp", "lava", "lemon", "lily", "lime", "lion", "lizard", "llama",
    "lotus", "lunar", "magnet", "mango", "maple", "marble", "meadow", "melon", "metal", "mint",
    "mirror", "moon", "moss", "motor", "mouse", "music", "nest", "noodle", "oasis", "ocean",
    "olive", "onion", "orange", "orbit", "otter", "paddle", "palm", "panda", "paper", "parrot",
    "peach", "pearl", "pebble", "pencil", "pepper", "piano", "pilot", "pine", "planet", "plum",
    "pocket", "pony", "potato", "prism", "quartz", "quill", "rabbit", "radar", "rain", "raven",
    "reef", "ribbon", "river", "robin", "rocket", "rose", "ruby", "saddle", "salmon", "sand",
    "satin", "seven", "shell", "silver", "snow", "solar", "spark", "spice", "spoon", "spring",
    "star", "stone", "storm", "sugar", "summer", "swan", "table", "tiger", "timber", "toast",
    "tomato", "topaz", "tower", "train", "tulip", "tundra", "turtle", "valley", "velvet", "violet",
    "wagon", "walnut", "water", "whale", "wheat", "willow", "window", "winter", "wolf", "wool",
    "yacht", "zebra",
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// A QR drawn as a camera would see it: 4 px a module, a grey background, some noise, the
    /// code off centre in a wider frame with padding at the end of each row.
    fn frame_of(text: &str, w: usize, h: usize, stride: usize) -> Vec<u8> {
        let q = qrcode::QrCode::new(text.as_bytes()).unwrap();
        let n = q.width();
        let colors = q.to_colors();
        let mut f = vec![170u8; stride * h];
        let (ox, oy, m) = (37, 29, 4);
        for y in 0..h {
            for x in 0..w {
                let (mx, my) = ((x as isize - ox) / m, (y as isize - oy) / m);
                let inside = x as isize >= ox && y as isize >= oy;
                let dark = inside
                    && (mx as usize) < n
                    && (my as usize) < n
                    && colors[my as usize * n + mx as usize] == qrcode::Color::Dark;
                let noise = ((x * 7 + y * 13) % 11) as u8;
                f[y * stride + x] = if dark { 30 + noise } else { 200 - noise };
            }
        }
        f
    }

    #[test]
    fn qr_read_from_a_camera_frame() {
        let c = Code([3; 10]);
        let at: SocketAddr = "192.168.99.20:47634".parse().unwrap();
        let text = payload(at, &c);
        let (w, h, stride) = (320, 260, 336);
        let f = frame_of(&text, w, h, stride);
        assert_eq!(read_qr(&f, w, h, stride).as_deref(), Some(text.as_str()));
        // Another QR (a web address) is not a pairing code; an empty frame reads nothing.
        let other = frame_of("https://example-shop.com/", w, h, stride);
        assert_eq!(read_qr(&other, w, h, stride), None);
        assert_eq!(read_qr(&vec![128; stride * h], w, h, stride), None);
        assert_eq!(read_qr(&f, w, h, 10), None);
    }

    #[test]
    fn code_written_and_read() {
        let c = Code::new().unwrap();
        assert_eq!(c.plain().len(), 16);
        assert_eq!(Code::parse(&c.text()), Some(c.clone()));
        assert_eq!(Code::parse(&c.plain().to_lowercase()), Some(c.clone()));
        let k = Code([0xff; 10]);
        assert_eq!(k.plain(), "ZZZZZZZZZZZZZZZZ");
        let z = Code([0; 10]);
        assert_eq!(Code::parse("OOOO OOOO-oooo-0000"), Some(z));
        assert_eq!(Code::parse("WQ7R-M4KX-2JHT-9P"), None);
        assert_eq!(Code::parse("WQ7R-M4KX-2JHT-9PZU"), None);
        assert_eq!(Code::typed("wq7rm4kx2j"), "WQ7R-M4KX-2J");
        let at: SocketAddr = "192.168.1.24:52731".parse().unwrap();
        assert_eq!(parse_scanned(&payload(at, &c)), Some((Some(at), c.clone())));
        assert_eq!(parse_scanned(&c.text()), Some((None, c)));
    }

    #[test]
    fn words_are_distinct_and_steady() {
        let mut w = WORDS.to_vec();
        w.sort();
        w.dedup();
        assert_eq!(w.len(), 256);
        let c = Code([7; 10]);
        let t = transcript(&c, &PublicKey([1; 32]), &[2; 16], &[3; 16]);
        assert_eq!(words_of(&t), words_of(&t));
        assert_ne!(t, transcript(&c, &PublicKey([1; 32]), &[2; 16], &[4; 16]));
    }

    fn phone() -> Phone {
        Phone {
            name: "Pixel 8".into(),
            os: "Android".into(),
            device: "phone-1".into(),
        }
    }

    fn gift() -> Gift {
        Gift {
            vault: vec![9; 300_000],
            key: Zeroizing::new([5; 32]),
            sealed: vec![1, 2, 3],
            password: true,
            place: Some(GiftPlace {
                cloud: Cloud::Microsoft,
                api: "https://graph.example-cloud.com".into(),
                account: "lea@example-studio.com".into(),
                folder: None,
                file: "vault.cleis".into(),
            }),
            secret: Some(GiftSecret {
                token: "t".into(),
                refresh: "r".into(),
                expires: 10,
            }),
        }
    }

    /// The whole exchange on this machine: beacon found, same words, the vault received.
    #[test]
    fn phone_finds_the_computer_and_gets_the_vault() {
        let code = Code::new().unwrap();
        let probe = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = probe.local_addr().unwrap().port();
        drop(probe);
        let mut host =
            Host::open(code.clone(), Some(SocketAddr::from(([127, 0, 0, 1], port)))).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let c = code.clone();
        let phone_side = std::thread::spawn(move || {
            let stop = AtomicBool::new(false);
            let at = find(&c, port, Duration::from_secs(10), &stop).unwrap();
            let j = join(at, &c, &phone()).unwrap();
            tx.send((j.words, j.computer.clone())).unwrap();
            j.receive(&stop).unwrap()
        });
        let asking = loop {
            host.beacon();
            if let Some(a) = host.poll("Studio PC").unwrap() {
                break a;
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        assert_eq!(asking.phone, phone());
        let (words, computer) = rx.recv().unwrap();
        assert_eq!(words, asking.words);
        assert_eq!(computer, "Studio PC");
        assert!(!asking.gone());
        asking.approve(&gift()).unwrap();
        let got = phone_side.join().unwrap().unwrap();
        let sent = gift();
        assert_eq!(got.vault, sent.vault);
        assert_eq!(*got.key, *sent.key);
        assert_eq!(got.sealed, sent.sealed);
        assert_eq!(got.place, sent.place);
        assert_eq!(got.secret, sent.secret);
        assert!(got.password);
    }

    #[test]
    fn wrong_code_and_refusal() {
        let code = Code::new().unwrap();
        let mut host = Host::open(code.clone(), Some("127.0.0.1:9".parse().unwrap())).unwrap();
        let at = SocketAddr::from(([127, 0, 0, 1], host.port()));
        let other = Code::new().unwrap();
        let wrong = std::thread::spawn(move || join(at, &other, &phone()).err());
        let mut tries = 0;
        while host.tries == 0 && tries < 200 {
            assert!(host.poll("Studio PC").unwrap().is_none());
            std::thread::sleep(Duration::from_millis(20));
            tries += 1;
        }
        assert_eq!(host.tries, 1);
        assert!(wrong.join().unwrap().is_some());

        let stop = Arc::new(AtomicBool::new(false));
        let s = stop.clone();
        let right = std::thread::spawn(move || {
            let j = join(at, &code, &phone()).unwrap();
            j.receive(&s).unwrap().is_none()
        });
        let asking = loop {
            if let Some(a) = host.poll("Studio PC").unwrap() {
                break a;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        asking.refuse();
        assert!(right.join().unwrap());
    }
}
