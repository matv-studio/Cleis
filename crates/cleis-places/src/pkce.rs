//! The browser's sign-in (RFC 8252, PKCE RFC 7636): a code verifier, the provider's answer on
//! a loopback address `http://127.0.0.1:<port>`, and the small page the browser shows then.

use data_encoding::BASE64URL_NOPAD as B64;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// What the browser's tab says once the answer came, in the app's language.
#[derive(Clone, Debug)]
pub struct Pages {
    pub signed_in: String,
    pub refused: String,
    /// `en`, `fr`.
    pub lang: String,
}

impl Default for Pages {
    fn default() -> Self {
        Self {
            signed_in: "Signed in. You can close this tab and go back to Cleis.".into(),
            refused: "Sign-in refused. Go back to Cleis to try again.".into(),
            lang: "en".into(),
        }
    }
}

type PagesOf = Box<dyn Fn() -> Pages + Send + Sync>;
static PAGES: OnceLock<PagesOf> = OnceLock::new();

/// The app's own words for the browser's tab (set once, at start).
pub fn set_pages(f: impl Fn() -> Pages + Send + Sync + 'static) {
    let _ = PAGES.set(Box::new(f));
}

fn pages() -> Pages {
    PAGES.get().map(|f| f()).unwrap_or_default()
}

/// `n` (at most 32) random bytes, base64url.
pub fn random_b64(n: usize) -> Result<String, String> {
    let r: [u8; 32] = seamline_crypto::random_bytes().map_err(|e| e.to_string())?;
    Ok(B64.encode(&r[..n.min(32)]))
}

pub fn pct(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn unpct(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => match u8::from_str_radix(&s[i + 1..i + 3], 16) {
                Ok(v) => {
                    out.push(v);
                    i += 3;
                    continue;
                }
                Err(_) => out.push(b'%'),
            },
            b'+' => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The same, with the other parameters of the answer (Google's picker adds
/// `picked_file_ids`, D-110).
pub fn parse_callback_full(
    line: &str,
    state: &str,
) -> Result<(String, Vec<(String, String)>), String> {
    let target = line.split_whitespace().nth(1).ok_or("bad request")?;
    let query = target.split_once('?').map(|(_, q)| q).unwrap_or("");
    let mut code = None;
    let mut got_state = None;
    let mut error = None;
    let mut extra = vec![];
    for kv in query.split('&') {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        match k {
            "code" => code = Some(unpct(v)),
            "state" => got_state = Some(unpct(v)),
            "error" => error = Some(unpct(v)),
            "error_description" => error = Some(unpct(v)),
            _ => extra.push((k.to_owned(), unpct(v))),
        }
    }
    if let Some(e) = error {
        return Err(e);
    }
    if got_state.as_deref() != Some(state) {
        return Err("the sign-in did not come from this request".into());
    }
    Ok((code.ok_or("no code")?, extra))
}

/// The browser's answer on the loopback address (5 minutes at most): the authorization code,
/// once `state` matches; the tab shows whether it worked.
pub fn wait_code(
    listener: &TcpListener,
    state: &str,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<String, String> {
    wait_callback(listener, state, cancel).map(|(code, _)| code)
}

/// [`wait_code`] with the other parameters of the answer.
pub fn wait_callback(
    listener: &TcpListener,
    state: &str,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<(String, Vec<(String, String)>), String> {
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let deadline = Instant::now() + Duration::from_secs(300);
    let code = loop {
        match listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(false).ok();
                stream.set_read_timeout(Some(Duration::from_secs(5))).ok();
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() || !line.starts_with("GET /") {
                    continue;
                }
                // Favicon and other requests of the browser.
                if !line.contains("state=") {
                    let _ = (&stream).write_all(
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                    continue;
                }
                let r = parse_callback_full(&line, state);
                let words = pages();
                let page = match &r {
                    Ok(_) => &words.signed_in,
                    Err(_) => &words.refused,
                };
                let body = format!(
                    "<!doctype html><html lang={lang}><meta charset=utf-8><title>Cleis</title><body style=\"font-family:system-ui;background:#1b1b1b;color:#eee;display:grid;place-items:center;height:90vh\"><p>{page}</p>",
                    lang = words.lang
                );
                let _ = (&stream).write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                );
                break r?;
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                    return Err("Cancelled".into());
                }
                if Instant::now() > deadline {
                    return Err("No answer from the browser".into());
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => return Err(e.to_string()),
        }
    };
    Ok(code)
}
