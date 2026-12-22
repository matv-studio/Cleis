//! D-104: the vault kept in a Microsoft (OneDrive app folder) or Google (Drive app data folder)
//! account, against a stand-in of both: sign-in through the browser (simulated on the loopback
//! address), the vault sent, found on a new computer, made when the account has none, tokens
//! renewed, access revoked.

use cleis_app::app::{CleisApp, Phase};
use cleis_app::theme;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Bounds, Entity, Point, TestAppContext, WindowBounds, WindowHandle, WindowOptions,
    base::Root, px, size,
};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

fn open(cx: &mut TestAppContext, path: &Path) -> (WindowHandle<Root>, Entity<CleisApp>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(true);
        theme::apply(&theme::Appearance::default(), cx);
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: size(px(1440.), px(900.)),
            })),
            ..Default::default()
        };
        let path = path.to_owned();
        let (w, app) = gpui_kit::open_window(opts, cx, move |window, cx| {
            cx.new(|cx| {
                let mut a = CleisApp::new(path, None, window, cx);
                a.no_shortcuts = true;
                a.autofill.dry_run = Some(vec![]);
                a
            })
        })
        .expect("window");
        (w.downcast::<Root>().expect("root"), app)
    })
}

fn act(
    cx: &mut TestAppContext,
    h: WindowHandle<Root>,
    f: impl FnOnce(&mut gpui_kit::Window, &mut gpui_kit::App),
) {
    cx.update_window(h.into(), |_, w, cx| f(w, cx)).unwrap();
    cx.run_until_parked();
}

fn window_has(cx: &mut TestAppContext, h: WindowHandle<Root>, id: &str) -> bool {
    let id = gpui_kit::SharedString::from(id.to_owned());
    cx.update_window(h.into(), move |_, w, _| w.try_find(id).is_some())
        .unwrap()
}

/// Waits (real time: the network runs on threads) until `f` holds.
/// Lot 74 (D-249): a settings page holds several former pages; `settings-body` scrolls until
/// the element `id` shows.
fn reveal(cx: &mut TestAppContext, h: WindowHandle<Root>, id: &str) {
    for _ in 0..40 {
        let key = gpui_kit::SharedString::from(id.to_owned());
        let step = cx
            .update_window(h.into(), move |_, w, _| {
                let Some(e) = w.try_find(key) else {
                    return 0.;
                };
                let Some(body) = w.try_find("settings-body").map(|b| b.bounds()) else {
                    return 0.;
                };
                let b = e.bounds();
                if b.origin.y < body.origin.y {
                    200.
                } else if b.origin.y + b.size.height > body.origin.y + body.size.height {
                    -200.
                } else {
                    0.
                }
            })
            .unwrap();
        if step == 0. {
            return;
        }
        act(cx, h, |w, cx| {
            w.scroll(
                "settings-body",
                gpui_kit::ScrollDelta::Pixels(gpui_kit::point(
                    gpui_kit::px(0.),
                    gpui_kit::px(step),
                )),
                cx,
            )
        });
    }
}

fn until(cx: &mut TestAppContext, what: &str, mut f: impl FnMut(&mut TestAppContext) -> bool) {
    for _ in 0..200 {
        cx.run_until_parked();
        if f(cx) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("timed out: {what}");
}

/// D-313: a calendar as it is read by days: a series (its `recurrence`) gives its occurrences
/// (three of them), each told by its series; `renamed`, on the series, is an occurrence changed
/// in the account.
fn by_days(list: &[serde_json::Value], google: bool) -> Vec<serde_json::Value> {
    let mut out = vec![];
    for e in list {
        let rule = &e["recurrence"];
        if rule.is_null() || rule.as_array().is_some_and(|a| a.is_empty()) {
            out.push(e.clone());
            continue;
        }
        let text = rule.to_string();
        let step = if text.contains("WEEKLY") || text.contains("weekly") {
            7
        } else {
            1
        };
        let id = e["id"].as_str().unwrap();
        for n in 0..3i64 {
            let mut o = e.clone();
            o.as_object_mut().unwrap().remove("recurrence");
            o.as_object_mut().unwrap().remove("renamed");
            for k in ["start", "end"] {
                for f in ["dateTime", "date"] {
                    if let Some(t) = e[k][f].as_str() {
                        let d = cleis_core::work::parse_iso(&t[..10]).unwrap() + n * step;
                        o[k][f] = format!("{}{}", cleis_core::work::iso(d), &t[10..]).into();
                    }
                }
            }
            if google {
                o["id"] = format!("{id}_{n}").into();
                o["recurringEventId"] = id.into();
            } else {
                o["id"] = format!("{id}-o{n}").into();
                o["seriesMasterId"] = id.into();
                o["type"] = "occurrence".into();
            }
            if n == 1 && e["renamed"].is_string() {
                o[if google { "summary" } else { "subject" }] = e["renamed"].clone();
            }
            out.push(o);
        }
    }
    out
}

/// The stand-in's state: files of both providers, the valid token, what was asked.
#[derive(Default)]
struct Cloud {
    /// Name → (version, bytes); one store per provider.
    onedrive: Mutex<HashMap<String, (u32, Vec<u8>)>>,
    gdrive: Mutex<HashMap<String, (u32, Vec<u8>)>>,
    /// The access token given last.
    token: Mutex<String>,
    /// Every token given: two places (OneDrive and Google, D-110) each keep their own.
    given: Mutex<Vec<String>>,
    tokens: AtomicU32,
    refreshes: AtomicU32,
    revoked: AtomicU32,
    /// Tokens that end at once (`expires_in: 1`).
    expiring: AtomicBool,
    /// The account named in the ID token.
    email: Mutex<String>,
    /// D-110: OneDrive's folders (paths from the top) for the folder list.
    od_folders: Mutex<Vec<String>>,
    /// D-163: Outlook's calendars (id, name, can edit) and their events; answers sent.
    calendars: Mutex<Vec<(String, String, bool)>>,
    /// 14/12/2026: calendars only in Outlook's "People's calendars" group (id, name, owner).
    people: Mutex<Vec<(String, String, String)>>,
    events: Mutex<HashMap<String, Vec<serde_json::Value>>>,
    answers: Mutex<Vec<(String, String)>>,
    /// What was asked to change of the events, as sent.
    patches: Mutex<Vec<serde_json::Value>>,
    made: AtomicU32,
    /// D-173: OneDrive files read (downloads).
    reads: AtomicU32,
    /// Mockup 69d: Outlook's contact folders (id, name) and contacts (folder, contact).
    ofolders: Mutex<Vec<(String, String)>>,
    ocontacts: Mutex<Vec<(String, serde_json::Value)>>,
    /// Mockup 88c: the shared mailboxes opened (`/users/<address>/…`, served as `/me/…`).
    users: Mutex<Vec<String>>,
    /// Mockup 88d: the e-mails sent (mailbox, message).
    sent: Mutex<Vec<(String, serde_json::Value)>>,
    /// Audit of 22/12/2026: OneDrive answers nothing it is sent (the network cut).
    refuse: AtomicBool,
}

fn id_token(email: &str) -> String {
    use data_encoding::BASE64URL_NOPAD as B;
    format!(
        "{}.{}.sig",
        B.encode(br#"{"alg":"RS256"}"#),
        B.encode(format!(r#"{{"email":"{email}"}}"#).as_bytes())
    )
}

fn unpct(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn reply(stream: &mut std::net::TcpStream, status: u16, headers: &[(&str, String)], body: &[u8]) {
    let mut head = format!(
        "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    for (k, v) in headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
}

fn fake_cloud() -> (String, Arc<Cloud>) {
    let state = Arc::new(Cloud::default());
    *state.email.lock().unwrap() = "lea@example-studio.com".into();
    let st = state.clone();
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let b2 = base.clone();
    std::thread::spawn(move || {
        for stream in l.incoming() {
            let Ok(mut stream) = stream else { continue };
            let st = st.clone();
            let base = b2.clone();
            std::thread::spawn(move || {
                let mut r = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if r.read_line(&mut line).is_err() {
                    return;
                }
                let mut parts = line.split_whitespace();
                let method = parts.next().unwrap_or("").to_owned();
                let target = parts.next().unwrap_or("").to_owned();
                let mut headers: HashMap<String, String> = HashMap::new();
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).is_err() || h == "\r\n" || h.is_empty() {
                        break;
                    }
                    if let Some((k, v)) = h.split_once(':') {
                        headers.insert(k.trim().to_lowercase(), v.trim().to_owned());
                    }
                }
                let len: usize = headers
                    .get("content-length")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
                let mut body = vec![0u8; len];
                let _ = r.read_exact(&mut body);
                let (path, query) = target.split_once('?').unwrap_or((&target, ""));
                // Mockup 88c: a shared mailbox's paths answered as the account's own.
                let mut mailbox = "me".to_owned();
                let shared_path;
                let path = match path.strip_prefix("/users/").and_then(|p| p.split_once('/')) {
                    Some((who, rest)) => {
                        mailbox = unpct(who);
                        st.users.lock().unwrap().push(mailbox.clone());
                        shared_path = format!("/me/{rest}");
                        shared_path.as_str()
                    }
                    None => path,
                };
                let q: HashMap<String, String> = query
                    .split('&')
                    .filter_map(|kv| kv.split_once('='))
                    .map(|(k, v)| (k.to_owned(), unpct(v)))
                    .collect();
                let json = |v: serde_json::Value| v.to_string().into_bytes();
                // The token endpoint.
                if method == "POST" && path == "/token" {
                    let form: HashMap<String, String> = String::from_utf8_lossy(&body)
                        .split('&')
                        .filter_map(|kv| kv.split_once('='))
                        .map(|(k, v)| (k.to_owned(), unpct(v)))
                        .collect();
                    let n = st.tokens.fetch_add(1, Ordering::SeqCst) + 1;
                    match form.get("grant_type").map(String::as_str) {
                        Some("authorization_code") => {
                            assert!(form.contains_key("code_verifier"), "PKCE");
                        }
                        Some("refresh_token") => {
                            st.refreshes.fetch_add(1, Ordering::SeqCst);
                        }
                        _ => {}
                    }
                    let token = format!("at{n}");
                    *st.token.lock().unwrap() = token.clone();
                    st.given.lock().unwrap().push(token.clone());
                    let expires = if st.expiring.load(Ordering::SeqCst) {
                        1
                    } else {
                        3600
                    };
                    let email = st.email.lock().unwrap().clone();
                    let v = serde_json::json!({
                        "access_token": token,
                        "refresh_token": format!("rt{n}"),
                        "expires_in": expires,
                        "id_token": id_token(&email),
                    });
                    reply(&mut stream, 200, &[], &json(v));
                    return;
                }
                if method == "POST" && path == "/revoke" {
                    st.revoked.fetch_add(1, Ordering::SeqCst);
                    reply(&mut stream, 200, &[], b"");
                    return;
                }
                // The download address OneDrive gives is signed: no token.
                if let Some(name) = path.strip_prefix("/dl/") {
                    st.reads.fetch_add(1, Ordering::SeqCst);
                    let name = unpct(name);
                    match st.onedrive.lock().unwrap().get(&name) {
                        Some((_, b)) => reply(&mut stream, 200, &[], b),
                        None => reply(&mut stream, 404, &[], b""),
                    }
                    return;
                }
                let ok = headers.get("authorization").is_some_and(|a| {
                    *a == format!("Bearer {}", st.token.lock().unwrap())
                        || st
                            .given
                            .lock()
                            .unwrap()
                            .iter()
                            .any(|t| *a == format!("Bearer {t}"))
                });
                if !ok {
                    reply(&mut stream, 401, &[], b"{}");
                    return;
                }
                // D-163: Outlook's calendars through Graph.
                if method == "GET" && path == "/me" {
                    let email = st.email.lock().unwrap().clone();
                    reply(
                        &mut stream,
                        200,
                        &[],
                        &json(serde_json::json!({ "mail": email })),
                    );
                    return;
                }
                // Mockup 88d: an e-mail sent.
                if method == "POST" && path == "/me/sendMail" {
                    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
                    st.sent.lock().unwrap().push((mailbox.clone(), v));
                    reply(&mut stream, 202, &[], b"");
                    return;
                }
                // Mockup 69d: Outlook's contacts and their folders.
                if path == "/me/contactFolders" {
                    let mut f = st.ofolders.lock().unwrap();
                    if method == "POST" {
                        let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
                        let id = format!("f{}", f.len() + 1);
                        f.push((id.clone(), v["displayName"].as_str().unwrap().to_owned()));
                        reply(&mut stream, 201, &[], &json(serde_json::json!({"id": id})));
                    } else {
                        let value: Vec<_> = f
                            .iter()
                            .map(|(id, n)| serde_json::json!({"id": id, "displayName": n}))
                            .collect();
                        reply(
                            &mut stream,
                            200,
                            &[],
                            &json(serde_json::json!({"value": value})),
                        );
                    }
                    return;
                }
                // (The account's own contacts of 66f below, when no mailbox is used.)
                let mailbox = !st.ofolders.lock().unwrap().is_empty();
                let folder_of = if path == "/me/contacts" {
                    mailbox.then(String::new)
                } else {
                    path.strip_prefix("/me/contactFolders/")
                        .and_then(|p| p.strip_suffix("/contacts"))
                        .map(str::to_owned)
                };
                if let Some(folder) = folder_of {
                    let mut all = st.ocontacts.lock().unwrap();
                    if method == "POST" {
                        let mut v: serde_json::Value = serde_json::from_slice(&body).unwrap();
                        let n = st.made.fetch_add(1, Ordering::SeqCst);
                        v["id"] = serde_json::json!(format!("c{n}"));
                        v["changeKey"] = serde_json::json!("k1");
                        v["lastModifiedDateTime"] = serde_json::json!("2026-12-09T10:00:00Z");
                        all.push((folder, v.clone()));
                        reply(&mut stream, 201, &[], &json(v));
                    } else {
                        let value: Vec<_> = all
                            .iter()
                            .filter(|(f, _)| *f == folder)
                            .map(|(_, v)| v.clone())
                            .collect();
                        reply(
                            &mut stream,
                            200,
                            &[],
                            &json(serde_json::json!({"value": value})),
                        );
                    }
                    return;
                }
                if let Some(id) = path.strip_prefix("/me/contacts/") {
                    let mut all = st.ocontacts.lock().unwrap();
                    let Some(i) = all.iter().position(|(_, v)| v["id"] == id) else {
                        reply(&mut stream, 404, &[], b"{}");
                        return;
                    };
                    if method == "DELETE" {
                        all.remove(i);
                        reply(&mut stream, 204, &[], b"");
                    } else {
                        let patch: serde_json::Value = serde_json::from_slice(&body).unwrap();
                        let v = &mut all[i].1;
                        for (k, x) in patch.as_object().unwrap() {
                            v[k] = x.clone();
                        }
                        let k = v["changeKey"].as_str().unwrap_or("k0").to_owned();
                        v["changeKey"] = serde_json::json!(format!("{k}+"));
                        let out = v.clone();
                        reply(&mut stream, 200, &[], &json(out));
                    }
                    return;
                }
                if method == "GET" && path == "/me/calendarGroups" {
                    reply(
                        &mut stream,
                        200,
                        &[],
                        &json(serde_json::json!({ "value": [
                            {"id": "g-mine", "name": "My Calendars"},
                            {"id": "g-people", "name": "People's calendars"},
                        ]})),
                    );
                    return;
                }
                if method == "GET" && path == "/me/calendarGroups/g-mine/calendars" {
                    reply(
                        &mut stream,
                        200,
                        &[],
                        &json(serde_json::json!({ "value": [] })),
                    );
                    return;
                }
                if method == "GET" && path == "/me/calendarGroups/g-people/calendars" {
                    let v: Vec<_> = st
                        .people
                        .lock()
                        .unwrap()
                        .iter()
                        .map(|(id, name, owner)| {
                            serde_json::json!({
                                "id": id, "name": name, "canEdit": false,
                                "isDefaultCalendar": false, "canShare": false,
                                "owner": {"name": name, "address": owner},
                            })
                        })
                        .collect();
                    reply(
                        &mut stream,
                        200,
                        &[],
                        &json(serde_json::json!({ "value": v })),
                    );
                    return;
                }
                if method == "GET" && path == "/me/calendars" {
                    let v: Vec<_> = st
                        .calendars
                        .lock()
                        .unwrap()
                        .iter()
                        .enumerate()
                        .map(|(i, (id, name, edit))| {
                            // D-249: a person's name is another person's calendar shared
                            // with the account.
                            let owner = if name.contains(' ') {
                                "nadia.petit@example-studio.com"
                            } else {
                                "lea@example-studio.com"
                            };
                            serde_json::json!({
                                "id": id, "name": name, "canEdit": edit,
                                "isDefaultCalendar": i == 0,
                                "allowedOnlineMeetingProviders": ["teamsForBusiness"],
                                "owner": {"name": name, "address": owner},
                            })
                        })
                        .collect();
                    reply(
                        &mut stream,
                        200,
                        &[],
                        &json(serde_json::json!({ "value": v })),
                    );
                    return;
                }
                if let Some(rest) = path.strip_prefix("/me/calendars/") {
                    let (cal, what) = rest.split_once('/').unwrap_or((rest, ""));
                    let cal = unpct(cal);
                    if method == "GET" && what == "calendarView" {
                        assert!(q.contains_key("startDateTime") && q.contains_key("endDateTime"));
                        let v = st
                            .events
                            .lock()
                            .unwrap()
                            .get(&cal)
                            .map(|l| by_days(l, false))
                            .unwrap_or_default();
                        reply(
                            &mut stream,
                            200,
                            &[],
                            &json(serde_json::json!({ "value": v })),
                        );
                        return;
                    }
                    // The events and the series themselves (D-313).
                    if method == "GET" && what == "events" {
                        assert!(q["$select"].contains("transactionId"));
                        let v = st.events.lock().unwrap().get(&cal).cloned();
                        reply(
                            &mut stream,
                            200,
                            &[],
                            &json(serde_json::json!({ "value": v.unwrap_or_default() })),
                        );
                        return;
                    }
                    if method == "POST" && what == "events" {
                        let mut v: serde_json::Value = serde_json::from_slice(&body).unwrap();
                        let n = st.made.fetch_add(1, Ordering::SeqCst) + 1;
                        v["id"] = format!("ev{n}").into();
                        v["changeKey"] = "c1".into();
                        v["isOrganizer"] = true.into();
                        if v["isOnlineMeeting"] == true {
                            v["onlineMeeting"] = serde_json::json!({
                                "joinUrl": format!("https://teams.microsoft.com/l/meetup-join/ev{n}")
                            });
                        }
                        st.events
                            .lock()
                            .unwrap()
                            .entry(cal)
                            .or_default()
                            .push(v.clone());
                        reply(&mut stream, 201, &[], &json(v));
                        return;
                    }
                }
                if let Some(rest) = path.strip_prefix("/me/events/") {
                    let (id, verb) = rest.split_once('/').unwrap_or((rest, ""));
                    let id = unpct(id);
                    let mut all = st.events.lock().unwrap();
                    let found = all.values_mut().find_map(|v| {
                        v.iter()
                            .position(|e| e["id"] == id.as_str())
                            .map(|i| (v, i))
                    });
                    let Some((list, i)) = found else {
                        reply(&mut stream, 404, &[], b"{}");
                        return;
                    };
                    match (method.as_str(), verb) {
                        ("GET", "") => {
                            let v = list[i].clone();
                            reply(&mut stream, 200, &[], &json(v));
                        }
                        ("PATCH", "") => {
                            let change: serde_json::Value = serde_json::from_slice(&body).unwrap();
                            st.patches.lock().unwrap().push(change.clone());
                            // Outlook: a rule or times given again reset the occurrences.
                            if change.get("recurrence").or(change.get("start")).is_some() {
                                list[i].as_object_mut().unwrap().remove("renamed");
                            }
                            for (k, v) in change.as_object().unwrap() {
                                list[i][k] = v.clone();
                            }
                            list[i]["changeKey"] = "c2".into();
                            let v = list[i].clone();
                            reply(&mut stream, 200, &[], &json(v));
                        }
                        ("DELETE", "") => {
                            list.remove(i);
                            reply(&mut stream, 204, &[], b"");
                        }
                        ("POST", verb) => {
                            st.answers.lock().unwrap().push((id, verb.to_owned()));
                            reply(&mut stream, 202, &[], b"");
                        }
                        _ => reply(&mut stream, 400, &[], b"{}"),
                    }
                    return;
                }
                // D-165: Google Calendar (the calendars of `calendars`, the first primary).
                if method == "GET" && path == "/calendar/v3/users/me/calendarList" {
                    let v: Vec<_> = st
                        .calendars
                        .lock()
                        .unwrap()
                        .iter()
                        .enumerate()
                        .map(|(i, (id, name, edit))| {
                            serde_json::json!({
                                "id": id, "summary": name, "primary": i == 0,
                                "accessRole": if *edit { "owner" } else { "reader" },
                            })
                        })
                        .collect();
                    reply(
                        &mut stream,
                        200,
                        &[],
                        &json(serde_json::json!({ "items": v })),
                    );
                    return;
                }
                if let Some(rest) = path.strip_prefix("/calendar/v3/calendars/") {
                    let (cal, rest) = rest.split_once('/').unwrap_or((rest, ""));
                    let cal = unpct(cal);
                    let id = rest.strip_prefix("events/").map(unpct);
                    let mut all = st.events.lock().unwrap();
                    match (method.as_str(), id) {
                        ("GET", None) => {
                            assert_eq!(q.get("singleEvents").map(String::as_str), Some("true"));
                            assert!(q.contains_key("timeMin") && q.contains_key("timeMax"));
                            let v = all.get(&cal).map(|l| by_days(l, true)).unwrap_or_default();
                            reply(
                                &mut stream,
                                200,
                                &[],
                                &json(serde_json::json!({ "items": v })),
                            );
                        }
                        ("POST", None) => {
                            let mut v: serde_json::Value = serde_json::from_slice(&body).unwrap();
                            let n = st.made.fetch_add(1, Ordering::SeqCst) + 1;
                            // An id chosen by the app (D-306): made once, 409 the second time.
                            match v["id"].as_str() {
                                Some(id) => {
                                    if all
                                        .get(&cal)
                                        .is_some_and(|l| l.iter().any(|e| e["id"] == id))
                                    {
                                        reply(
                                            &mut stream,
                                            409,
                                            &[],
                                            &json(serde_json::json!({ "error": {
                                                "code": 409,
                                                "message": "The requested identifier already exists."
                                            }})),
                                        );
                                        return;
                                    }
                                }
                                None => v["id"] = format!("gev{n}").into(),
                            }
                            v["etag"] = "\"e1\"".into();
                            v["organizer"] = serde_json::json!({ "self": true });
                            if v["conferenceData"]["createRequest"].is_object() {
                                assert_eq!(
                                    q.get("conferenceDataVersion").map(String::as_str),
                                    Some("1")
                                );
                                v["hangoutLink"] =
                                    format!("https://meet.google.com/new-{n}").into();
                            }
                            all.entry(cal).or_default().push(v.clone());
                            reply(&mut stream, 200, &[], &json(v));
                        }
                        (m, Some(id)) => {
                            let Some(list) = all.get_mut(&cal) else {
                                reply(&mut stream, 404, &[], b"{}");
                                return;
                            };
                            let Some(i) = list.iter().position(|e| e["id"] == id.as_str()) else {
                                reply(&mut stream, 404, &[], b"{}");
                                return;
                            };
                            match m {
                                "GET" => {
                                    let v = list[i].clone();
                                    reply(&mut stream, 200, &[], &json(v));
                                }
                                "PATCH" => {
                                    let change: serde_json::Value =
                                        serde_json::from_slice(&body).unwrap();
                                    st.patches.lock().unwrap().push(change.clone());
                                    for (k, v) in change.as_object().unwrap() {
                                        list[i][k] = v.clone();
                                    }
                                    if let Some(me) = change["attendees"]
                                        .as_array()
                                        .and_then(|a| a.iter().find(|x| x["self"] == true))
                                    {
                                        st.answers.lock().unwrap().push((
                                            id.clone(),
                                            me["responseStatus"].as_str().unwrap().to_owned(),
                                        ));
                                    }
                                    list[i]["etag"] = "\"e2\"".into();
                                    let v = list[i].clone();
                                    reply(&mut stream, 200, &[], &json(v));
                                }
                                "DELETE" => {
                                    list.remove(i);
                                    reply(&mut stream, 204, &[], b"");
                                }
                                _ => reply(&mut stream, 400, &[], b"{}"),
                            }
                        }
                        _ => reply(&mut stream, 400, &[], b"{}"),
                    }
                    return;
                }
                // Mockup 66f: the account's contacts (Graph), read once.
                if path == "/me/contacts" {
                    let v = serde_json::json!({ "value": [{
                        "displayName": "Nora Fictive", "givenName": "Nora", "surname": "Fictive",
                        "emailAddresses": [{"address": "nora@example-client.com"}],
                        "mobilePhone": "+33 6 99 00 00 41", "businessPhones": [], "homePhones": [],
                        "companyName": "Example Client", "jobTitle": "Producer"
                    }]});
                    reply(&mut stream, 200, &[], &json(v));
                    return;
                }
                // D-110: OneDrive's own folders (a whole-drive access).
                if path == "/me/drive/root" {
                    reply(&mut stream, 200, &[], b"{}");
                    return;
                }
                let children = if path == "/me/drive/root/children" {
                    Some(String::new())
                } else {
                    path.strip_prefix("/me/drive/root:/")
                        .and_then(|p| p.strip_suffix(":/children"))
                        .map(unpct)
                };
                if let Some(under) = children {
                    let all = st.od_folders.lock().unwrap();
                    let value: Vec<_> = all
                        .iter()
                        .filter_map(|f| {
                            let rest = if under.is_empty() {
                                f.as_str()
                            } else {
                                f.strip_prefix(&format!("{under}/"))?
                            };
                            (!rest.contains('/')).then(
                                || serde_json::json!({"name": rest, "folder": {"childCount": 0}}),
                            )
                        })
                        .chain(std::iter::once(serde_json::json!({"name": "notes.txt"})))
                        .collect();
                    reply(
                        &mut stream,
                        200,
                        &[],
                        &json(serde_json::json!({ "value": value })),
                    );
                    return;
                }
                // Mockup 69c: the files of a folder of the app folder (a shared sync's).
                if let Some(under) = path
                    .strip_prefix("/me/drive/special/approot:/")
                    .and_then(|p| p.strip_suffix(":/children"))
                    .map(unpct)
                {
                    let files = st.onedrive.lock().unwrap();
                    let mut names: Vec<String> = files
                        .keys()
                        .filter_map(|k| k.strip_prefix(&format!("{under}/")))
                        .map(|rest| rest.split('/').next().unwrap_or_default().to_owned())
                        .collect();
                    names.dedup();
                    if names.is_empty() {
                        reply(&mut stream, 404, &[], b"{}");
                        return;
                    }
                    let value: Vec<_> = names
                        .iter()
                        .map(|n| serde_json::json!({ "name": n }))
                        .collect();
                    reply(
                        &mut stream,
                        200,
                        &[],
                        &json(serde_json::json!({ "value": value })),
                    );
                    return;
                }
                // OneDrive's app folder.
                if path == "/me/drive/special/approot" {
                    reply(&mut stream, 200, &[], b"{}");
                    return;
                }
                let item = path
                    .strip_prefix("/me/drive/special/approot:/")
                    .map(|r| (r, ""))
                    .or_else(|| path.strip_prefix("/me/drive/root:/").map(|r| (r, "root:/")));
                if let Some((rest, at)) = item {
                    let (name, content) = match rest.strip_suffix(":/content") {
                        Some(n) => (format!("{at}{}", unpct(n)), true),
                        None => (format!("{at}{}", unpct(rest)), false),
                    };
                    let mut files = st.onedrive.lock().unwrap();
                    match (method.as_str(), content) {
                        ("GET", false) => match files.get(&name) {
                            Some((v, _)) => {
                                let meta = serde_json::json!({
                                    "eTag": format!("\"e{v}\""),
                                    "@microsoft.graph.downloadUrl": format!("{base}/dl/{}", name.replace('/', "%2F")),
                                });
                                reply(&mut stream, 200, &[], &json(meta));
                            }
                            None => reply(&mut stream, 404, &[], b"{}"),
                        },
                        ("PUT", true) if st.refuse.load(Ordering::SeqCst) => {
                            reply(&mut stream, 503, &[], b"{}")
                        }
                        ("PUT", true) => {
                            let now = files.get(&name).map(|(v, _)| format!("\"e{v}\""));
                            let fine = match (headers.get("if-match"), &now) {
                                (Some(m), Some(n)) => m == n,
                                (Some(_), None) => false,
                                (None, None) => headers.contains_key("if-none-match"),
                                (None, Some(_)) => false,
                            };
                            if !fine {
                                reply(&mut stream, 412, &[], b"{}");
                                return;
                            }
                            let v = files.get(&name).map_or(1, |(v, _)| v + 1);
                            files.insert(name, (v, body));
                            reply(&mut stream, 201, &[], b"{}");
                        }
                        ("DELETE", false) => {
                            files.remove(&name);
                            reply(&mut stream, 204, &[], b"");
                        }
                        _ => reply(&mut stream, 400, &[], b"{}"),
                    }
                    return;
                }
                // Google Drive's app data folder (files by id = their name here).
                // Mockup 69c: every name of the app data folder.
                if path == "/drive/v3/files" && method == "GET" && q.contains_key("pageSize") {
                    assert_eq!(q.get("spaces").map(String::as_str), Some("appDataFolder"));
                    let files = st.gdrive.lock().unwrap();
                    let list: Vec<_> = files
                        .keys()
                        .filter(|k| !k.contains('/'))
                        .map(|k| serde_json::json!({ "name": k }))
                        .collect();
                    reply(
                        &mut stream,
                        200,
                        &[],
                        &json(serde_json::json!({ "files": list })),
                    );
                    return;
                }
                if path == "/drive/v3/files" && method == "GET" {
                    let want = q.get("q").cloned().unwrap_or_default();
                    let mut name = want.split('\'').nth(1).unwrap_or_default().to_owned();
                    // D-110: a picked folder: the drive's space, files by their parent.
                    if want.contains(" in parents") {
                        assert_eq!(q.get("spaces").map(String::as_str), Some("drive"));
                        let parent = want.split('\'').nth(3).unwrap_or_default();
                        name = format!("{parent}/{name}");
                    } else {
                        assert_eq!(q.get("spaces").map(String::as_str), Some("appDataFolder"));
                    }
                    let files = st.gdrive.lock().unwrap();
                    let list: Vec<_> = files
                        .get(&name)
                        .map(|(v, _)| serde_json::json!({"id": name, "version": v.to_string()}))
                        .into_iter()
                        .collect();
                    reply(
                        &mut stream,
                        200,
                        &[],
                        &json(serde_json::json!({ "files": list })),
                    );
                    return;
                }
                if path == "/drive/v3/about" {
                    let email = st.email.lock().unwrap().clone();
                    reply(
                        &mut stream,
                        200,
                        &[],
                        &json(serde_json::json!({"user": {"emailAddress": email}})),
                    );
                    return;
                }
                if let Some(id) = path.strip_prefix("/drive/v3/files/") {
                    let id = unpct(id);
                    // The folder picked in Google's window (D-110).
                    if q.contains_key("fields") && id == "fold1" {
                        let meta = serde_json::json!({"id": "fold1", "name": "Admin", "mimeType": "application/vnd.google-apps.folder"});
                        reply(&mut stream, 200, &[], &json(meta));
                        return;
                    }
                    let mut files = st.gdrive.lock().unwrap();
                    match method.as_str() {
                        "GET" => match files.get(&id) {
                            Some((_, b)) => reply(&mut stream, 200, &[], b),
                            None => reply(&mut stream, 404, &[], b"{}"),
                        },
                        "DELETE" => {
                            files.remove(&id);
                            reply(&mut stream, 204, &[], b"");
                        }
                        _ => reply(&mut stream, 400, &[], b"{}"),
                    }
                    return;
                }
                if path == "/upload/drive/v3/files" && method == "POST" {
                    // multipart/related: the metadata, then the file.
                    let ct = headers.get("content-type").cloned().unwrap_or_default();
                    let boundary = ct.split("boundary=").nth(1).unwrap_or_default().to_owned();
                    let sep = format!("--{boundary}");
                    let text = body.clone();
                    let s = String::from_utf8_lossy(&text);
                    let meta_start = s.find("{").unwrap();
                    let meta_end = s[meta_start..].find("}\r\n").unwrap() + meta_start + 1;
                    let meta: serde_json::Value =
                        serde_json::from_str(&s[meta_start..meta_end]).unwrap();
                    let parent = meta["parents"][0].as_str().unwrap_or_default().to_owned();
                    let name = if parent == "appDataFolder" {
                        meta["name"].as_str().unwrap().to_owned()
                    } else {
                        format!("{parent}/{}", meta["name"].as_str().unwrap())
                    };
                    // The file: after the second part's blank line, up to the last separator.
                    let second = find(&text, sep.as_bytes(), meta_end).unwrap();
                    let start = find(&text, b"\r\n\r\n", second).unwrap() + 4;
                    let end = rfind(&text, format!("\r\n{sep}--").as_bytes()).unwrap();
                    let mut files = st.gdrive.lock().unwrap();
                    files.insert(name, (1, text[start..end].to_vec()));
                    reply(&mut stream, 200, &[], b"{}");
                    return;
                }
                if let Some(id) = path.strip_prefix("/upload/drive/v3/files/") {
                    let id = unpct(id);
                    let mut files = st.gdrive.lock().unwrap();
                    let v = files.get(&id).map_or(1, |(v, _)| v + 1);
                    files.insert(id, (v, body));
                    reply(&mut stream, 200, &[], b"{}");
                    return;
                }
                reply(&mut stream, 404, &[], b"{}");
            });
        }
    });
    (base, state)
}

fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    hay[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| p + from)
}

fn rfind(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).rposition(|w| w == needle)
}

/// Clicks `id`, which opens the provider's page, and the browser comes back with the code. The
/// browser answers before the test executor runs the wait (it would run it to its end).
fn sign_in_with(
    cx: &mut TestAppContext,
    h: WindowHandle<Root>,
    app: &Entity<CleisApp>,
    id: &'static str,
) {
    sign_in_ticking(cx, h, app, id, &[]);
}

/// The same, with boxes of the dialog ticked before Continue (01/12/2026: the browser opens
/// on Continue only).
fn sign_in_ticking(
    cx: &mut TestAppContext,
    h: WindowHandle<Root>,
    app: &Entity<CleisApp>,
    id: &'static str,
    ticks: &[&'static str],
) {
    cx.update_window(h.into(), |_, w, cx| w.click(id, cx))
        .unwrap();
    app.read_with(cx, |a, _| {
        let c = a.cloud.as_ref().expect("the dialog");
        assert!(!c.started && c.url.is_none(), "no browser before Continue");
    });
    for t in ticks {
        click_now(cx, h, t);
    }
    click_now(cx, h, "cloud-continue");
    browser_returns(cx, app);
    std::thread::sleep(std::time::Duration::from_millis(50));
    cx.run_until_parked();
}

/// The browser: it comes back to Cleis' loopback address with the code and the state.
fn browser_returns(cx: &mut TestAppContext, app: &Entity<CleisApp>) {
    let url = app.read_with(cx, |a, _| {
        a.cloud
            .as_ref()
            .and_then(|c| c.url.clone())
            .expect("the provider's page")
    });
    let q: HashMap<String, String> = url
        .split_once('?')
        .unwrap()
        .1
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k.to_owned(), unpct(v)))
        .collect();
    let redirect = q["redirect_uri"].clone();
    assert!(redirect.starts_with("http://127.0.0.1:"));
    assert_eq!(q["code_challenge_method"], "S256");
    // The calendar ticked: asked on the same page (not with Google's picker).
    if app.read_with(cx, |a, _| a.contacts_wanted) && !q.contains_key("trigger_onepick") {
        assert!(
            q["scope"].contains("Contacts.Read") || q["scope"].contains("contacts.readonly"),
            "{}",
            q["scope"]
        );
    }
    let calendar = app.read_with(cx, |a, _| a.cloud.as_ref().is_some_and(|c| c.calendar));
    if calendar && !q.contains_key("trigger_onepick") {
        assert!(
            q["scope"].contains("Calendars.ReadWrite") || q["scope"].contains("calendar.events"),
            "{}",
            q["scope"]
        );
    }
    // D-110: Google's picker comes with drive.file alone, folders only.
    let picker = q.get("trigger_onepick").is_some_and(|v| v == "true");
    if picker {
        assert_eq!(q["scope"], "https://www.googleapis.com/auth/drive.file");
        assert_eq!(q["allow_folder_selection"], "true");
        assert_eq!(q["access_type"], "offline");
    } else if q["scope"].contains("drive.appdata") {
        assert_eq!(q["access_type"], "offline");
    } else {
        assert!(q["scope"].contains("Files.ReadWrite") && q["scope"].contains("offline_access"));
    }
    let state = q["state"].clone();
    let addr = redirect.trim_start_matches("http://").to_owned();
    let picked = if picker { "&picked_file_ids=fold1" } else { "" };
    std::thread::spawn(move || {
        let mut s = std::net::TcpStream::connect(addr).unwrap();
        let _ = s.write_all(
            format!("GET /?code=4%2Fabc&state={state}{picked} HTTP/1.1\r\nHost: x\r\n\r\n")
                .as_bytes(),
        );
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        assert!(out.contains("Signed in"), "{out}");
    });
}

/// The browser comes back refused (the person closed Google's or Microsoft's page): the wait
/// ends at once and the dialog offers to try again.
fn browser_refuses(cx: &mut TestAppContext, app: &Entity<CleisApp>) {
    let url = app.read_with(cx, |a, _| {
        a.cloud.as_ref().and_then(|c| c.url.clone()).unwrap()
    });
    let q: HashMap<String, String> = url
        .split_once('?')
        .unwrap()
        .1
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k.to_owned(), unpct(v)))
        .collect();
    let (state, addr) = (
        q["state"].clone(),
        q["redirect_uri"].trim_start_matches("http://").to_owned(),
    );
    std::thread::spawn(move || {
        let mut s = std::net::TcpStream::connect(addr).unwrap();
        let _ = s.write_all(
            format!("GET /?error=access_denied&state={state} HTTP/1.1\r\nHost: x\r\n\r\n")
                .as_bytes(),
        );
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
    });
}

/// Clicks `id` without letting the test executor run the browser wait (see [`sign_in_with`]).
fn click_now(cx: &mut TestAppContext, h: WindowHandle<Root>, id: &'static str) {
    cx.update_window(h.into(), |_, w, cx| w.click(id, cx))
        .unwrap();
}

fn unlock(cx: &mut TestAppContext, h: WindowHandle<Root>) {
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
}

/// Scenario: Settings › Account › Microsoft › Sign in; the browser comes back; the open vault goes
/// to OneDrive's app folder and syncs there. On a new computer, Sign in › Microsoft finds it; the
/// master password opens it there.
#[gpui_kit::test]
fn onedrive_account_and_new_computer(cx: &mut TestAppContext) {
    let (base, st) = fake_cloud();
    let hosts = cleis_app::cloud::CloudHosts::stand_in(&base);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    app.update(cx, |a, _| a.cloud_hosts = hosts.clone());
    cx.run_until_parked();
    unlock(cx, h);
    act(cx, h, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, h, |w, cx| w.click("set-Account", cx));
    // D-173: a file of the Library (one piece), kept beside the vault at the place.
    let file = cleis_core::PageId::new();
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let space = s.vault.home_space();
        let key = s.vault.blob_key(space).unwrap();
        let sealed = key.seal(file, 0, b"a photo").unwrap();
        s.vault.put_sealed_blob(space, file, 0, &sealed).unwrap();
    });
    // Choosing does not sign in yet; Sign in opens Microsoft's page.
    act(cx, h, |w, cx| w.click("acc-microsoft", cx));
    app.read_with(cx, |a, _| assert!(a.cloud.is_none() && a.github.is_none()));
    sign_in_with(cx, h, &app, "acc-signin");
    until(cx, "the vault sent to OneDrive", |_| {
        st.onedrive.lock().unwrap().contains_key("vault.cleis")
    });
    until(cx, "signed in", |cx| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else {
                return false;
            };
            a.cloud.is_none() && cleis_app::screens::account::signed_in(s)
        })
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.sync.provider, cleis_app::sync::Provider::OneDrive);
        let r = s.sync.remote.as_ref().unwrap();
        assert_eq!(r.account(), Some("lea@example-studio.com"));
        // The tokens stay sealed in the vault, never in the settings file beside it.
        let conf = std::fs::read_to_string(cleis_app::sync::config_path(&path)).unwrap();
        assert!(!conf.contains("at1") && !conf.contains("rt1"));
        assert_eq!(s.sync.secret(&s.vault).refresh, "rt1");
    });
    assert!(window_has(cx, h, "acc-revoke"));
    until(cx, "the piece beside the vault", |_| {
        st.onedrive
            .lock()
            .unwrap()
            .keys()
            .any(|k| k.starts_with(&format!("vault.f.{file}.0.")))
    });
    // Nothing changed since: the place's file is not read again.
    app.update(cx, |a, cx| a.sync_now(cx));
    until(cx, "synced", |cx| {
        app.read_with(
            cx,
            |a, _| matches!(&a.phase, Phase::Main(s) if !s.sync.busy),
        )
    });
    let reads = st.reads.load(Ordering::SeqCst);
    app.update(cx, |a, cx| a.sync_now(cx));
    until(cx, "synced again", |cx| {
        app.read_with(cx, |a, _| matches!(&a.phase, Phase::Main(s) if !s.sync.busy && s.sync.last_error.is_none()))
    });
    assert_eq!(
        st.reads.load(Ordering::SeqCst),
        reads,
        "not downloaded again"
    );

    // 22/12/2026: a send that failed is sent at the next sync, though nothing changed since.
    let wiki = app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let e = cleis_core::Entry::new(s.vault.home_space(), "Example Wiki");
        s.vault.put_entry(&e).unwrap();
        e.id
    });
    let there = |st: &Cloud| {
        let f = dir.path().join("there.cleis");
        std::fs::write(&f, &st.onedrive.lock().unwrap()["vault.cleis"].1).unwrap();
        let v = cleis_store::LockedVault::open(&f)
            .unwrap()
            .unlock(cleis_app::demo::PASSWORD)
            .unwrap();
        v.entries().unwrap().iter().any(|e| e.id == wiki)
    };
    st.refuse.store(true, Ordering::SeqCst);
    app.update(cx, |a, cx| a.sync_now(cx));
    until(cx, "the send refused", |cx| {
        app.read_with(cx, |a, _| matches!(&a.phase, Phase::Main(s) if !s.sync.busy && s.sync.last_error.is_some()))
    });
    st.refuse.store(false, Ordering::SeqCst);
    assert!(!there(&st));
    app.update(cx, |a, cx| a.sync_now(cx));
    until(cx, "synced at last", |cx| {
        app.read_with(cx, |a, _| matches!(&a.phase, Phase::Main(s) if !s.sync.busy && s.sync.last_error.is_none()))
    });
    assert!(there(&st), "the item reached the place");

    // A new computer: Sign in › Microsoft, the vault of the account comes; its password opens it.
    let (h2, app2) = open(cx, &dir.path().join("new/vault.cleis"));
    app2.update(cx, |a, _| a.cloud_hosts = hosts.clone());
    cx.run_until_parked();
    // 01/12/2026: the calendar asked on the same page as the vault.
    // Mockup 66f: the contacts too, read once and added.
    sign_in_ticking(
        cx,
        h2,
        &app2,
        "signin-microsoft",
        &["cloud-calendar", "cloud-contacts"],
    );
    until(cx, "the vault found", |cx| {
        app2.read_with(cx, |a, _| match &a.phase {
            Phase::Welcome(w) => w.restore.as_ref().is_some_and(|r| !r.found.is_empty()),
            _ => false,
        })
    });
    assert!(window_has(cx, h2, "signed-as"));
    act(cx, h2, |w, cx| {
        w.click("restore-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.click("restore-go", cx);
    });
    until(cx, "the vault open on the new computer", |cx| {
        app2.read_with(cx, |a, _| matches!(a.phase, Phase::Main(_)))
    });
    app2.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.entries.is_empty());
        assert_eq!(s.sync.provider, cleis_app::sync::Provider::OneDrive);
    });
    until(cx, "the account's contacts added", |cx| {
        app2.read_with(cx, |a, _| {
            matches!(&a.phase, Phase::Main(s) if s.contacts.iter().any(|c| c.given == "Nora"))
        })
    });
    app2.update(cx, |a, cx| a.sync_now(cx));
    until(cx, "the piece read from the place", |cx| {
        app2.read_with(cx, |a, _| {
            matches!(&a.phase, Phase::Main(s) if s.vault.sealed_blob(file, 0).ok().flatten().is_some())
        })
    });
    until(
        cx,
        "Outlook's calendars connected with the vault's sign-in",
        |cx| {
            app2.read_with(cx, |a, _| {
                let Phase::Main(s) = &a.phase else {
                    return false;
                };
                s.prefs.calendar.outside.iter().any(|c| {
                    c.is_account() && c.provider() == Some(cleis_core::outside::Provider::Microsoft)
                })
            })
        },
    );
    app2.read_with(cx, |a, _| assert!(a.calendar_after.is_none()));
}

/// Scenario: a new computer signs in with Google and the account has no vault yet: the vault is
/// made here and goes to Drive's app data folder once its recovery key is put away. Tokens that
/// end are renewed with the refresh token; Revoke access takes Cleis' access away on Google.
#[gpui_kit::test]
fn google_drive_new_vault_renewal_and_revoke(cx: &mut TestAppContext) {
    let (base, st) = fake_cloud();
    let hosts = cleis_app::cloud::CloudHosts::stand_in(&base);
    let dir = tempfile::tempdir().unwrap();
    let (h, app) = open(cx, &dir.path().join("new/vault.cleis"));
    app.update(cx, |a, _| a.cloud_hosts = hosts.clone());
    cx.run_until_parked();
    sign_in_with(cx, h, &app, "signin-google");
    until(cx, "no vault on the account: made here", |cx| {
        app.read_with(cx, |a, _| a.cloud_after.is_some())
    });
    app.read_with(cx, |a, _| {
        assert!(a.cloud.is_none());
        let Phase::Welcome(w) = &a.phase else {
            panic!()
        };
        assert_eq!(w.choice, Some(cleis_app::screens::welcome::Start::Account));
    });
    assert!(window_has(cx, h, "signed-as") && window_has(cx, h, "create"));
    act(cx, h, |w, cx| {
        w.click("new-password", cx);
        w.input("correct horse battery staple", cx);
        w.click("confirm-password", cx);
        w.input("correct horse battery staple", cx);
        w.click("create", cx);
    });
    until(cx, "the vault made", |cx| {
        app.read_with(cx, |a, _| matches!(a.phase, Phase::Main(_)))
    });
    // Nothing sent before the recovery key is put away.
    assert!(st.gdrive.lock().unwrap().is_empty());
    act(cx, h, |w, cx| w.click("recovery-key-done", cx));
    until(cx, "the vault sent to Google Drive", |_| {
        st.gdrive.lock().unwrap().contains_key("vault.cleis")
    });
    until(cx, "synced", |cx| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else {
                return false;
            };
            !s.sync.busy && s.sync.last_sync.is_some()
        })
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.sync.provider, cleis_app::sync::Provider::GoogleDrive);
        assert!(cleis_app::screens::account::signed_in(s));
    });

    // The token ends: renewed before the next sync, with the refresh token, and kept.
    st.expiring.store(true, Ordering::SeqCst);
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let key = s.sync.secret_key();
        let mut sec = s.sync.secret(&s.vault);
        sec.expires = cleis_core::now() - 10;
        let _ = s.vault.set_org_setting(&key, &Some(sec));
    });
    let before = st.gdrive.lock().unwrap()["vault.cleis"].0;
    app.update(cx, |a, cx| a.sync_now(cx));
    until(cx, "renewed and synced", |cx| {
        st.refreshes.load(Ordering::SeqCst) >= 1
            && app.read_with(cx, |a, _| {
                let Phase::Main(s) = &a.phase else {
                    return false;
                };
                !s.sync.busy && s.sync.last_error.is_none()
            })
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let sec = s.sync.secret(&s.vault);
        assert_eq!(sec.token, *st.token.lock().unwrap(), "the new token kept");
        assert!(!sec.refresh.is_empty());
    });
    assert!(st.gdrive.lock().unwrap()["vault.cleis"].0 >= before);

    // Revoke access: confirmed, Google's grant taken away, this computer signed out.
    act(cx, h, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, h, |w, cx| w.click("set-Account", cx));
    act(cx, h, |w, cx| w.click("acc-revoke", cx));
    act(cx, h, |w, cx| w.click("confirm-ok", cx));
    until(cx, "revoked", |_| st.revoked.load(Ordering::SeqCst) == 1);
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!cleis_app::screens::account::signed_in(s));
        assert!(s.sync.remote.is_none());
    });
}

/// Two computers write the same OneDrive file: the second, refused (its copy is older), merges
/// what the first sent and sends again; nothing is lost.
#[gpui_kit::test]
fn onedrive_conflict_merges(cx: &mut TestAppContext) {
    let (base, st) = fake_cloud();
    let api = base.clone();
    let place = cleis_app::remote::RemotePlace::OneDrive {
        path: "vault.cleis".into(),
        api,
        account: "lea@example-studio.com".into(),
        folder: None,
    };
    *st.token.lock().unwrap() = "t".into();
    let secret = cleis_app::remote::Secret {
        token: "t".into(),
        ..Default::default()
    };
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a.bin");
    std::fs::write(&a, b"first").unwrap();
    // Nothing there yet: the version read is none, and sending makes it.
    let tmp = dir.path().join("read.bin");
    let v = cleis_app::remote::download(&place, &secret, &tmp).unwrap();
    assert!(v.is_none());
    cleis_app::remote::upload(&place, &secret, &a, v.clone()).unwrap();
    // A second write over the same "nothing" is refused: the file appeared meanwhile.
    assert_eq!(
        cleis_app::remote::upload(&place, &secret, &a, v),
        Err(cleis_app::remote::RemoteError::Conflict)
    );
    let v = cleis_app::remote::download(&place, &secret, &tmp).unwrap();
    assert_eq!(std::fs::read(&tmp).unwrap(), b"first");
    std::fs::write(&a, b"second").unwrap();
    cleis_app::remote::upload(&place, &secret, &a, v.clone()).unwrap();
    // The old version is refused now.
    assert_eq!(
        cleis_app::remote::upload(&place, &secret, &a, v),
        Err(cleis_app::remote::RemoteError::Conflict)
    );
    // The account key beside it (D-96), then removed with the vault.
    cleis_app::remote::remove(&place, &secret).unwrap();
    assert!(st.onedrive.lock().unwrap().is_empty());
    // Google: the same, with versions compared before sending.
    let g = cleis_app::remote::RemotePlace::GoogleDrive {
        name: "vault.cleis".into(),
        api: base,
        account: String::new(),
        folder: None,
    };
    let v = cleis_app::remote::download(&g, &secret, &tmp).unwrap();
    assert!(v.is_none());
    cleis_app::remote::upload(&g, &secret, &a, v.clone()).unwrap();
    assert_eq!(
        cleis_app::remote::upload(&g, &secret, &a, v),
        Err(cleis_app::remote::RemoteError::Conflict)
    );
    let v = cleis_app::remote::download(&g, &secret, &tmp).unwrap();
    assert_eq!(std::fs::read(&tmp).unwrap(), b"second");
    std::fs::write(&a, b"third").unwrap();
    cleis_app::remote::upload(&g, &secret, &a, v.clone()).unwrap();
    assert_eq!(
        cleis_app::remote::upload(&g, &secret, &a, v),
        Err(cleis_app::remote::RemoteError::Conflict)
    );
    assert_eq!(st.gdrive.lock().unwrap()["vault.cleis"].1, b"third");
    // A wrong token: said plainly.
    let bad = cleis_app::remote::Secret {
        token: "nope".into(),
        ..Default::default()
    };
    let e = cleis_app::remote::check(&g, &bad).unwrap_err();
    assert!(e.to_string().contains("sign in again"), "{e}");
    let _ = cx;
}

fn settings_sync(cx: &mut TestAppContext, h: WindowHandle<Root>) {
    act(cx, h, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, h, |w, cx| w.click("set-Sync & backups", cx));
}

/// Scenario (mockups 49f, 49g, D-110): Sync & backups, no place: Add a place › OneDrive, tick
/// Custom folder; signed in, OneDrive's folders are listed; Cleis (new) is opened and used: the
/// vault goes to `Cleis/vault.cleis` at the drive's top. Then Add a place › Google Drive with
/// Custom folder: Google's picker gives the folder; that place becomes a copy of the first and
/// gets the vault in the folder picked.
#[gpui_kit::test]
fn chosen_folders_and_a_copy_place(cx: &mut TestAppContext) {
    let (base, st) = fake_cloud();
    *st.od_folders.lock().unwrap() = vec!["Documents".into(), "Documents/Admin".into()];
    let hosts = cleis_app::cloud::CloudHosts::stand_in(&base);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    app.update(cx, |a, _| a.cloud_hosts = hosts.clone());
    cx.run_until_parked();
    unlock(cx, h);
    settings_sync(cx, h);
    assert!(window_has(cx, h, "sync-local"));
    act(cx, h, |w, cx| w.click("place-add", cx));
    for id in [
        "add-gdrive",
        "add-onedrive",
        "add-folder",
        "add-github",
        "add-sftp",
    ] {
        assert!(window_has(cx, h, id), "{id}");
    }
    click_now(cx, h, "add-onedrive");
    click_now(cx, h, "cloud-continue");
    let first = app.read_with(cx, |a, _| a.cloud.as_ref().unwrap().url.clone().unwrap());
    assert!(first.contains("AppFolder"), "unticked: the app folder only");
    // Closed in the browser: the dialog stays, with the box to tick.
    browser_refuses(cx, &app);
    std::thread::sleep(std::time::Duration::from_millis(50));
    cx.run_until_parked();
    assert!(window_has(cx, h, "cloud-custom") && window_has(cx, h, "cloud-retry"));
    // Ticked: back to Continue; the sign-in starts again with the wider access.
    click_now(cx, h, "cloud-custom");
    app.read_with(cx, |a, _| {
        let c = a.cloud.as_ref().unwrap();
        assert!(c.custom && !c.started && c.error.is_none());
    });
    click_now(cx, h, "cloud-continue");
    app.read_with(cx, |a, _| {
        let c = a.cloud.as_ref().unwrap();
        assert!(c.custom);
        assert!(!c.url.as_ref().unwrap().contains("AppFolder"));
    });
    browser_returns(cx, &app);
    std::thread::sleep(std::time::Duration::from_millis(50));
    until(cx, "OneDrive's folders listed", |cx| {
        app.read_with(cx, |a, _| {
            a.cloud
                .as_ref()
                .and_then(|c| c.pick.as_ref())
                .is_some_and(|p| p.items.is_some())
        })
    });
    app.read_with(cx, |a, _| {
        let p = a.cloud.as_ref().unwrap().pick.as_ref().unwrap();
        // Folders only (the file is not listed), and Cleis offered first since it is not there.
        assert_eq!(p.items.as_deref(), Some(&["Documents".to_owned()][..]));
    });
    act(cx, h, |w, cx| w.click("folder-1", cx));
    until(cx, "Documents opened", |cx| {
        app.read_with(cx, |a, _| {
            a.cloud
                .as_ref()
                .and_then(|c| c.pick.as_ref())
                .is_some_and(|p| p.items.as_deref() == Some(&["Admin".to_owned()][..]))
        })
    });
    act(cx, h, |w, cx| w.click("folder-up", cx));
    until(cx, "back at the top", |cx| {
        app.read_with(cx, |a, _| {
            a.cloud
                .as_ref()
                .and_then(|c| c.pick.as_ref())
                .is_some_and(|p| p.path.is_empty() && p.items.is_some())
        })
    });
    act(cx, h, |w, cx| w.click("folder-0", cx));
    act(cx, h, |w, cx| w.click("folder-use", cx));
    until(cx, "the vault sent to Cleis/ in OneDrive", |_| {
        st.onedrive
            .lock()
            .unwrap()
            .contains_key("root:/Cleis/vault.cleis")
    });
    until(cx, "main place synced", |cx| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else {
                return false;
            };
            a.cloud.is_none() && !s.sync.busy && s.sync.last_sync.is_some()
        })
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let r = s.sync.remote.as_ref().unwrap();
        assert_eq!(r.custom_folder().map(|f| f.id.as_str()), Some("Cleis"));
        assert!(r.label().contains("OneDrive › Cleis › vault.cleis"));
        assert!(s.sync.copies.is_empty());
    });

    // Google Drive, Custom folder: its picker; the place is a copy of OneDrive.
    act(cx, h, |w, cx| w.click("place-add", cx));
    click_now(cx, h, "add-gdrive");
    click_now(cx, h, "cloud-continue");
    browser_refuses(cx, &app);
    std::thread::sleep(std::time::Duration::from_millis(50));
    cx.run_until_parked();
    click_now(cx, h, "cloud-custom");
    click_now(cx, h, "cloud-continue");
    browser_returns(cx, &app);
    std::thread::sleep(std::time::Duration::from_millis(50));
    until(cx, "the vault sent to the folder picked", |_| {
        st.gdrive.lock().unwrap().contains_key("fold1/vault.cleis")
    });
    until(cx, "the copy synced", |cx| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else {
                return false;
            };
            s.sync
                .copies
                .first()
                .is_some_and(|c| !c.busy && c.last_sync.is_some())
        })
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.sync.provider, cleis_app::sync::Provider::OneDrive);
        let c = &s.sync.copies[0];
        assert_eq!(c.provider, cleis_app::sync::Provider::GoogleDrive);
        let r = c.remote.as_ref().unwrap();
        assert_eq!(r.account(), Some("lea@example-studio.com"));
        assert!(c.label().contains("Google Drive › Admin › vault.cleis"));
        // Each place has its own secret, sealed in the vault.
        assert!(!s.sync.copy_secret(&s.vault, &c.id).token.is_empty());
        assert_ne!(
            s.sync.copy_secret(&s.vault, &c.id).refresh,
            s.sync.secret(&s.vault).refresh
        );
    });
    assert!(window_has(cx, h, "place-main-chip") && window_has(cx, h, "copy-chip-0"));

    // Make main: Google Drive leads, OneDrive becomes its copy; both still in step.
    let copy = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.sync.copies[0].id.clone()
    });
    act(cx, h, |w, cx| {
        w.click(
            gpui_kit::SharedString::from(format!("place-more-{copy}")),
            cx,
        )
    });
    act(cx, h, |w, cx| {
        w.click(
            gpui_kit::SharedString::from(format!("place-main-{copy}")),
            cx,
        )
    });
    until(cx, "swapped and synced", |cx| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else {
                return false;
            };
            s.sync.provider == cleis_app::sync::Provider::GoogleDrive
                && !s.sync.busy
                && s.sync.copies.first().is_some_and(|c| !c.busy)
        })
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(
            s.sync.copies[0].provider,
            cleis_app::sync::Provider::OneDrive
        );
        assert!(s.sync.last_error.is_none() && s.sync.copies[0].last_error.is_none());
    });
    // Disconnect the copy: one place left.
    let copy = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.sync.copies[0].id.clone()
    });
    act(cx, h, |w, cx| {
        w.click(
            gpui_kit::SharedString::from(format!("place-more-{copy}")),
            cx,
        )
    });
    act(cx, h, |w, cx| {
        w.click(
            gpui_kit::SharedString::from(format!("place-off-{copy}")),
            cx,
        )
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.sync.copies.is_empty());
        assert!(s.sync.copy_secret(&s.vault, &copy).token.is_empty());
    });
}

/// Scenario (mockup 49f): two folders; the second added becomes a copy and gets the vault;
/// disconnecting the main one makes the copy the main place.
#[gpui_kit::test]
fn folder_places_main_and_copy(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (a_dir, b_dir) = (dir.path().join("a"), dir.path().join("b"));
    std::fs::create_dir_all(&a_dir).unwrap();
    std::fs::create_dir_all(&b_dir).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    unlock(cx, h);
    app.update(cx, |a, cx| {
        a.set_sync_folder(&a_dir, cleis_app::sync::Provider::Folder, cx);
        a.set_sync_folder(&b_dir, cleis_app::sync::Provider::Folder, cx);
    });
    cx.run_until_parked();
    assert!(a_dir.join("demo.cleis").exists() && b_dir.join("demo.cleis").exists());
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(
            s.sync.place.as_deref(),
            Some(a_dir.join("demo.cleis").as_path())
        );
        assert_eq!(s.sync.copies.len(), 1);
        assert!(s.sync.copies[0].last_sync.is_some());
    });
    // Kept beside the vault, read again after a restart.
    let conf = cleis_app::sync::load_config(&path);
    assert_eq!(conf.copies.len(), 1);
    settings_sync(cx, h);
    // 01/12/2026: the copy leaves the contacts out: its file holds none, the row says Partial;
    // the choice is kept in the copy's file and in the settings beside the vault.
    let contacts_in = |p: &std::path::Path| -> i64 {
        rusqlite::Connection::open(p)
            .unwrap()
            .query_row(
                "SELECT count(*) FROM records WHERE kind = 'contact'",
                [],
                |r| r.get(0),
            )
            .unwrap()
    };
    assert!(contacts_in(&b_dir.join("demo.cleis")) > 0);
    let copy = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.sync.copies[0].id.clone(),
        _ => panic!(),
    });
    let more: &'static str = Box::leak(format!("place-more-{copy}").into_boxed_str());
    let item: &'static str = Box::leak(format!("kept-contacts-{copy}").into_boxed_str());
    act(cx, h, |w, cx| w.click(more, cx));
    assert!(window_has(cx, h, item));
    act(cx, h, |w, cx| w.click(item, cx));
    cx.run_until_parked();
    assert_eq!(contacts_in(&b_dir.join("demo.cleis")), 0);
    assert!(
        contacts_in(&a_dir.join("demo.cleis")) > 0,
        "the main place keeps them"
    );
    let partial: &'static str = Box::leak(format!("place-partial-{copy}").into_boxed_str());
    assert!(window_has(cx, h, partial));
    assert!(
        window_has(cx, h, "place-partial-main"),
        "every place shows what it keeps (74k)"
    );
    let conf = cleis_app::sync::load_config(&path);
    assert!(!conf.copies[0].kept.keeps("contacts") && conf.kept.keeps("contacts"));
    // Taken back in: sent again at once.
    act(cx, h, |w, cx| w.click(item, cx));
    cx.run_until_parked();
    assert!(contacts_in(&b_dir.join("demo.cleis")) > 0);
    act(cx, h, |w, cx| w.press("escape", cx));
    act(cx, h, |w, cx| w.click("place-more-main", cx));
    act(cx, h, |w, cx| w.click("place-off-main", cx));
    act(cx, h, |w, cx| w.click("confirm-ok", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(
            s.sync.place.as_deref(),
            Some(b_dir.join("demo.cleis").as_path())
        );
        assert!(s.sync.copies.is_empty());
    });
    // D-208: the folder's Cleis data erased, then the place disconnected; the vault stays.
    act(cx, h, |w, cx| w.click("place-more-main", cx));
    act(cx, h, |w, cx| w.click("place-erase-main", cx));
    act(cx, h, |w, cx| w.click("confirm-ok", cx));
    until(cx, "erased there", |cx| {
        app.read_with(
            cx,
            |a, _| matches!(&a.phase, Phase::Main(s) if s.sync.place.is_none()),
        )
    });
    assert!(!b_dir.join("demo.cleis").exists());
    assert!(path.exists(), "the vault here stays");
}

/// The browser's answer to Cleis' Outlook sign-in (D-163): the calendars asked for.
fn outlook_browser(cx: &mut TestAppContext, app: &Entity<CleisApp>) {
    account_browser(cx, app, "Calendars.ReadWrite");
}

/// The browser's answer to an account's sign-in (Outlook, Google): `scope` asked for.
fn account_browser(cx: &mut TestAppContext, app: &Entity<CleisApp>, scope: &str) {
    let url = app.read_with(cx, |a, _| a.outlook_url.clone().expect("Microsoft's page"));
    let q: HashMap<String, String> = url
        .split_once('?')
        .unwrap()
        .1
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k.to_owned(), unpct(v)))
        .collect();
    assert!(q["scope"].contains(scope));
    let (state, addr) = (
        q["state"].clone(),
        q["redirect_uri"].trim_start_matches("http://").to_owned(),
    );
    std::thread::spawn(move || {
        let mut s = std::net::TcpStream::connect(addr).unwrap();
        let _ = s.write_all(
            format!("GET /?code=4%2Fabc&state={state} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes(),
        );
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
    });
}

/// Scenario (D-163): Settings › Calendar › Outlook › Connect an account; the browser comes
/// back; the account's calendars are listed (the default one shown, one read only) and read: a
/// Teams meeting with its link and my answer. Answered Yes, changed, a new one with a Teams
/// meeting, deleted: each reaches Outlook. Changed or deleted in Outlook: Cleis follows.
#[gpui_kit::test]
fn outlook_calendars_read_and_written(cx: &mut TestAppContext) {
    let (base, st) = fake_cloud();
    *st.calendars.lock().unwrap() = vec![
        ("cal-a".into(), "Calendar".into(), true),
        ("cal-b".into(), "Holidays".into(), false),
    ];
    let today = cleis_app::screens::agenda::today();
    let iso = |d: i64, h: u32| format!("{}T{h:02}:00:00.0000000", cleis_core::work::iso(d));
    st.events.lock().unwrap().insert(
        "cal-a".into(),
        vec![serde_json::json!({
            "id": "m1", "changeKey": "k1", "subject": "Client review",
            "start": {"dateTime": iso(today + 1, 13), "timeZone": "UTC"},
            "end": {"dateTime": iso(today + 1, 14), "timeZone": "UTC"},
            "isAllDay": false, "isOrganizer": false, "type": "singleInstance",
            "organizer": {"emailAddress": {"name": "Ines Moreau", "address": "ines@example-client.com"}},
            "onlineMeeting": {"joinUrl": "https://teams.microsoft.com/l/meetup-join/m1"},
            "responseStatus": {"response": "tentativelyAccepted"},
            "bodyPreview": "The whole agenda",
            "body": {"contentType": "html", "content": "<p>The whole agenda</p>"},
            "isReminderOn": true, "reminderMinutesBeforeStart": 15,
        })],
    );
    st.events.lock().unwrap().insert(
        "cal-b".into(),
        vec![serde_json::json!({
            "id": "h1", "changeKey": "k1", "subject": "Studio closed",
            "start": {"dateTime": iso(today + 5, 0), "timeZone": "UTC"},
            "end": {"dateTime": iso(today + 6, 0), "timeZone": "UTC"},
            "isAllDay": true, "isOrganizer": false, "type": "singleInstance",
        })],
    );
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    app.update(cx, |a, _| {
        a.cloud_hosts = cleis_app::cloud::CloudHosts::stand_in(&base)
    });
    cx.run_until_parked();
    unlock(cx, h);
    act(cx, h, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.settings_page = "Accounts";
        }
        cx.notify();
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("set-outlook-add", cx));
    // 17/12/2026: the sign-in dialog first, the browser on Continue.
    act(cx, h, |w, cx| w.click("set-connect-microsoft", cx));
    assert!(
        window_has(cx, h, "cloud-vault"),
        "Sync my Private Data offered, unticked"
    );
    click_now(cx, h, "cloud-continue");
    outlook_browser(cx, &app);
    let key_a = "ms:lea@example-studio.com:cal-a".to_owned();
    let key_b = "ms:lea@example-studio.com:cal-b".to_owned();
    let local = |cx: &mut TestAppContext, title: &str| {
        let title = title.to_owned();
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.agenda.events.iter().find(|e| e.title == title).cloned(),
            _ => None,
        })
    };
    until(cx, "the meeting read", |cx| {
        local(cx, "Client review").is_some()
    });
    // Asked before the sign-in: no "Use it for" after it.
    assert!(!window_has(cx, h, "use-for"));
    // D-250: the same account keeps the vault without a new sign-in.
    let card = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        cleis_app::screens::accounts::cards(s)
            .iter()
            .position(|c| c.address == "lea@example-studio.com")
            .unwrap()
    });
    let use_it = format!("acc-sync-switch-{card}");
    reveal(cx, h, &use_it);
    act(cx, h, |w, cx| w.click(use_it.clone(), cx));
    until(cx, "the vault kept in Lea's OneDrive", |cx| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s
                .sync
                .remote
                .iter()
                .chain(s.sync.copies.iter().filter_map(|c| c.remote.as_ref()))
                .any(|r| {
                    matches!(r, cleis_app::remote::RemotePlace::OneDrive { account, .. }
                        if account == "lea@example-studio.com")
                }),
            _ => false,
        })
    });
    // Mockup 79c (D-261): the switch turned off again (a question for the main place); nothing
    // of the account keeps the vault.
    act(cx, h, |w, cx| w.click(use_it.clone(), cx));
    if window_has(cx, h, "confirm-ok") {
        act(cx, h, |w, cx| w.click("confirm-ok", cx));
    }
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(
            !s.sync
                .remote
                .iter()
                .chain(s.sync.copies.iter().filter_map(|c| c.remote.as_ref()))
                .any(
                    |r| matches!(r, cleis_app::remote::RemotePlace::OneDrive { account, .. }
                    if account == "lea@example-studio.com")
                ),
            "off: no longer kept there"
        );
    });
    // Mockup 74c: written at once (16/12/2026: read only is set in Settings › Accounts only,
    // no pencil in the Calendar's sidebar).
    let mode = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            cleis_app::screens::accounts::mode(
                &s.prefs.calendar,
                cleis_core::outside::Provider::Microsoft,
                "lea@example-studio.com",
            )
        })
    };
    assert_eq!(mode(cx), cleis_app::screens::accounts::Mode::Write);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    assert!(!window_has(cx, h, "cal-acc-write-lea@example-studio.com"));
    // Mockup 74f: a calendar's colour by right-click in the sidebar.
    let row = format!("out-{key_a}");
    act(cx, h, |w, cx| w.right_click(row.clone(), cx));
    act(cx, h, |w, cx| w.click("cx-col-purple", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s
            .prefs
            .calendar
            .outside
            .iter()
            .find(|c| c.key == key_a)
            .unwrap();
        assert_eq!(c.colour, cleis_core::work::Colour::Purple);
        assert!(s.ctx.is_none(), "closed by the pick");
    });
    act(cx, h, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let a_ = s
            .prefs
            .calendar
            .outside
            .iter()
            .find(|c| c.key == key_a)
            .unwrap();
        let b_ = s
            .prefs
            .calendar
            .outside
            .iter()
            .find(|c| c.key == key_b)
            .unwrap();
        assert!(a_.shown && a_.writable() && !b_.shown && !b_.writable());
        assert!(a_.owner().is_none() && b_.owner().is_none());
    });
    // 16/12/2026: another person's calendar (Nadia's, shared with Lea; Gilles' in Outlook's
    // "People's calendars") is not taken; a calendar the account added (Teams) is read as one
    // of its own, never shared as Lea's.
    st.calendars
        .lock()
        .unwrap()
        .push(("cal-n".into(), "Nadia Petit".into(), false));
    st.people.lock().unwrap().push((
        "cal-g".into(),
        "Gilles Example".into(),
        "gilles@example-studio.com".into(),
    ));
    st.people.lock().unwrap().push((
        "cal-off".into(),
        "Team days off".into(),
        "lea@example-studio.com".into(),
    ));
    app.update(cx, cleis_app::outlook::read_accounts);
    let key_n = "ms:lea@example-studio.com:cal-n".to_owned();
    let key_off = "ms:lea@example-studio.com:cal-off".to_owned();
    until(cx, "the added calendar listed", |cx| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.prefs.calendar.outside.iter().any(|c| c.key == key_off),
            _ => false,
        })
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let keys: Vec<&str> = s
            .prefs
            .calendar
            .outside
            .iter()
            .map(|c| c.key.as_str())
            .collect();
        assert!(!keys.contains(&key_n.as_str()), "{keys:?}");
        assert!(!keys.contains(&"ms:lea@example-studio.com:cal-g"));
        let off = s
            .prefs
            .calendar
            .outside
            .iter()
            .find(|c| c.key == key_off)
            .unwrap();
        assert_eq!(
            off.owner(),
            Some(""),
            "an added calendar is not the account's"
        );
        assert_eq!(
            cleis_app::screens::agenda_org::cal_share(s, &off.key),
            cleis_core::work::Share::Nobody
        );
        assert_ne!(
            cleis_app::screens::agenda_org::cal_share(s, &key_a),
            cleis_core::work::Share::Nobody
        );
    });
    let m = local(cx, "Client review").unwrap();
    let r = m.outside.clone().unwrap();
    assert_eq!(
        r.join.as_deref(),
        Some("https://teams.microsoft.com/l/meetup-join/m1")
    );
    assert_eq!(r.answer.as_deref(), Some("tentative"));
    assert_eq!(r.organizer.as_deref(), Some("Ines Moreau"));
    assert_eq!(m.id, cleis_app::outlook::event_id(&key_a, "m1"));
    until(cx, "the holiday read", |cx| {
        local(cx, "Studio closed").is_some()
    });
    let closed = local(cx, "Studio closed").unwrap();
    assert_eq!((closed.day, closed.start), (today + 5, None));

    // Yes: sent to Outlook.
    app.update(cx, |a, cx| a.answer_outside(m.id, "accepted", cx));
    until(cx, "the answer sent", |_| {
        st.answers
            .lock()
            .unwrap()
            .iter()
            .any(|(id, v)| id == "m1" && v == "accept")
    });
    // Renamed in Cleis: Outlook follows.
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            let e = s.agenda.events.iter_mut().find(|e| e.id == m.id).unwrap();
            e.title = "Client review (cut 2)".into();
            let e = e.clone();
            s.vault.put_event(&e).unwrap();
        }
        cleis_app::outlook::read_outlook(a, cx);
        // Audit of 22/12/2026: changed again before Outlook has answered.
        if let Phase::Main(s) = &mut a.phase {
            let e = s.agenda.events.iter_mut().find(|e| e.id == m.id).unwrap();
            e.title = "Client review (cut 3)".into();
            let e = e.clone();
            s.vault.put_event(&e).unwrap();
        }
    });
    until(cx, "the change sent", |_| {
        st.events.lock().unwrap()["cal-a"]
            .iter()
            .any(|e| e["subject"] == "Client review (cut 2)")
    });
    // Only the title went: its text, its reminder are as they were.
    {
        let all = st.events.lock().unwrap();
        let e = all["cal-a"].iter().find(|e| e["id"] == "m1").unwrap();
        assert_eq!(e["body"]["content"], "<p>The whole agenda</p>");
        assert_eq!(e["isReminderOn"], true);
    }
    // The later change is kept, and goes at the next round.
    until(cx, "the round over", |cx| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.agenda.outside_busy.is_empty(),
            _ => false,
        })
    });
    assert!(local(cx, "Client review (cut 3)").is_some());
    app.update(cx, cleis_app::outlook::read_accounts);
    until(cx, "the later change sent", |_| {
        st.events.lock().unwrap()["cal-a"]
            .iter()
            .any(|e| e["subject"] == "Client review (cut 3)")
    });
    // A new event in Outlook's calendar, with a Teams meeting.
    let home = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.vault.home_space(),
        _ => panic!(),
    });
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            let e = cleis_core::work::Event {
                space: home,
                title: "Edit session".into(),
                day: today + 2,
                end_day: today + 2,
                start: Some(10 * 60),
                end: Some(11 * 60),
                outside: Some(cleis_core::outside::OutsideRef {
                    calendar: key_a.clone(),
                    teams: true,
                    ..Default::default()
                }),
                ..Default::default()
            };
            s.vault.put_event(&e).unwrap();
            s.agenda.events.push(e);
        }
        cleis_app::outlook::read_outlook(a, cx);
    });
    until(cx, "the new event in Outlook, with its Teams link", |cx| {
        local(cx, "Edit session").is_some_and(|e| {
            e.outside.as_ref().is_some_and(|r| {
                !r.id.is_empty()
                    && r.join
                        .as_deref()
                        .is_some_and(|j| j.contains("teams.microsoft.com"))
                    && e.id == cleis_app::outlook::event_id(&key_a, &r.id)
            })
        })
    });
    assert!(st.events.lock().unwrap()["cal-a"].iter().any(
        |e| e["subject"] == "Edit session" && e["onlineMeetingProvider"] == "teamsForBusiness"
    ));
    // Deleted in Cleis: gone from Outlook.
    let edit = local(cx, "Edit session").unwrap();
    app.update(cx, |a, cx| {
        a.delete_work(Some(edit.id), None, cx);
        cleis_app::outlook::read_outlook(a, cx);
    });
    until(cx, "the deletion sent", |_| {
        !st.events.lock().unwrap()["cal-a"]
            .iter()
            .any(|e| e["subject"] == "Edit session")
    });
    // Changed, then deleted, in Outlook: Cleis follows.
    st.events.lock().unwrap().get_mut("cal-a").unwrap()[0]["subject"] =
        "Client review (final)".into();
    app.update(cx, cleis_app::outlook::read_outlook);
    until(cx, "the change read", |cx| {
        local(cx, "Client review (final)").is_some()
    });
    st.events.lock().unwrap().get_mut("cal-a").unwrap().clear();
    app.update(cx, cleis_app::outlook::read_outlook);
    until(cx, "the deletion read", |cx| {
        local(cx, "Client review (final)").is_none()
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.vault.events().unwrap().iter().any(|e| e.id == m.id));
    });
    // Mockup 66e: no task sent while the calendar's Tasks box is unticked; ticked, my task is
    // written there as an event (not read back as one), ✓ once done, deleted with it.
    let task = cleis_core::work::Task {
        space: home,
        title: "Send the invoices".into(),
        day: Some(today + 3),
        time: Some(9 * 60),
        duration: Some(60),
        ..Default::default()
    };
    let tid = task.id;
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.vault.put_task(&task).unwrap();
            s.agenda.tasks.push(task.clone());
        }
        cleis_app::outlook::read_outlook(a, cx);
    });
    cx.run_until_parked();
    let in_outlook = |title: &str| {
        st.events.lock().unwrap()["cal-a"]
            .iter()
            .any(|e| e["subject"] == title)
    };
    assert!(!in_outlook("Send the invoices"), "off by default");
    // Mockup 69e: the account read and written (My calendar into cal-a), then its Tasks switch.
    let card = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        cleis_app::screens::accounts::cards(s)
            .iter()
            .position(|c| c.address == "lea@example-studio.com")
            .expect("Lea's account")
    });
    let seg0 = format!("set-acc-seg-{card}");
    reveal(cx, h, &seg0);
    act(cx, h, |w, cx| {
        w.within(seg0.clone()).click("set-acc-rw", cx)
    });
    let ka = key_a.clone();
    app.update(cx, |a, cx| {
        a.calendar_prefs_with(
            move |p| {
                for c in p.outside.iter_mut().filter(|c| c.mine) {
                    c.mine = false;
                }
                if let Some(c) = p.outside.iter_mut().find(|c| c.key == ka) {
                    c.mine = true;
                }
            },
            cx,
        )
    });
    // Mockup 84f: tasks go where new events go, the calendar marked Default.
    let written = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.prefs.calendar.outside.iter().any(|c| c.mine && c.tasks)
        })
    };
    let kd = key_a.clone();
    app.update(cx, |a, cx| {
        a.calendar_prefs_with(
            move |p| cleis_app::screens::accounts::make_default(p, &kd),
            cx,
        )
    });
    let default_key = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => cleis_app::outlook::default_calendar(s),
        _ => None,
    });
    assert_eq!(default_key.as_deref(), Some(key_a.as_str()));
    assert!(written(cx));
    // 17/12/2026: the account's Tasks switch, off then on again.
    let sw = format!("set-acc-tasks-{card}");
    reveal(cx, h, &sw);
    act(cx, h, |w, cx| w.click(sw.clone(), cx));
    assert!(!written(cx), "Tasks off: written nowhere");
    act(cx, h, |w, cx| w.click(sw.clone(), cx));
    assert!(written(cx), "Tasks on again");
    until(cx, "the task written as an event", |cx| {
        app.update(cx, cleis_app::outlook::read_outlook);
        cx.run_until_parked();
        in_outlook("Send the invoices")
    });
    app.update(cx, cleis_app::outlook::read_outlook);
    cx.run_until_parked();
    assert!(
        local(cx, "Send the invoices").is_none(),
        "its copy is not read back as an event"
    );
    // 17/12/2026: the copy carries the task's id (Graph's transactionId), so another computer
    // of mine knows it for a copy.
    assert!(
        st.events.lock().unwrap()["cal-a"]
            .iter()
            .any(|e| e["subject"] == "Send the invoices"
                && e["transactionId"] == cleis_app::outlook::task_tx(tid).as_str()
                && e["showAs"] == "free"),
        "the copy names its task, and doesn't make me busy"
    );
    // 17/12/2026 (user's report: tasks written twice): a copy written by another computer of
    // mine (or whose answer was lost) is found by its transactionId, never written again, and
    // two copies of one task are taken back to one.
    let tx = cleis_app::outlook::task_tx(tid);
    {
        let mut evs = st.events.lock().unwrap();
        let cal = evs.get_mut("cal-a").unwrap();
        let mut twin = cal
            .iter()
            .find(|e| e["transactionId"] == tx.as_str())
            .unwrap()
            .clone();
        twin["id"] = serde_json::json!("twin-copy");
        cal.push(twin);
    }
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            if let Some(k) = s.agenda.tasks.iter_mut().find(|k| k.id == tid) {
                k.outside = None;
                k.title = "Send the invoices today".into();
            }
            s.task_copies.remove(&tid);
            s.agenda.task_twice_checked.clear();
        }
        cleis_app::outlook::read_outlook(a, cx);
    });
    let copies = |tx: &str| {
        st.events.lock().unwrap()["cal-a"]
            .iter()
            .filter(|e| e["transactionId"] == tx)
            .map(|e| e["subject"].as_str().unwrap_or_default().to_owned())
            .collect::<Vec<_>>()
    };
    until(cx, "one copy, changed", |_| {
        copies(&tx) == vec!["Send the invoices today".to_owned()]
    });
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase
            && let Some(k) = s.agenda.tasks.iter_mut().find(|k| k.id == tid)
        {
            k.title = "Send the invoices".into();
        }
        cleis_app::outlook::read_outlook(a, cx);
    });
    until(cx, "still one copy", |_| {
        copies(&tx) == vec!["Send the invoices".to_owned()]
    });
    app.update(cx, |a, cx| {
        a.toggle_task(tid, cx);
        cleis_app::outlook::read_outlook(a, cx);
    });
    until(cx, "done: ✓", |_| in_outlook("✓ Send the invoices"));
    app.update(cx, |a, cx| {
        a.delete_work(None, Some(tid), cx);
        cleis_app::outlook::read_outlook(a, cx);
    });
    until(cx, "deleted with the task", |_| {
        !in_outlook("✓ Send the invoices")
    });
    // Mockup 69e: an event of My calendar written there too, kept up to date, not read back
    // as a second event, deleted with it; Read only takes the copies back.
    let ev = cleis_core::work::Event {
        space: home,
        title: "Studio lunch".into(),
        day: today + 2,
        end_day: today + 2,
        start: Some(12 * 60),
        end: Some(13 * 60),
        ..Default::default()
    };
    let eid = ev.id;
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.vault.put_event(&ev).unwrap();
            s.agenda.events.push(ev.clone());
        }
        cleis_app::outlook::read_outlook(a, cx);
    });
    until(cx, "My calendar's event written", |_| {
        in_outlook("Studio lunch")
    });
    app.update(cx, cleis_app::outlook::read_outlook);
    cx.run_until_parked();
    let count = |cx: &mut TestAppContext, title: &str| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.agenda.events.iter().filter(|e| e.title == title).count()
        })
    };
    assert_eq!(count(cx, "Studio lunch"), 1, "its copy is not read back");
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase
            && let Some(e) = s.agenda.events.iter_mut().find(|e| e.id == eid)
        {
            e.title = "Studio lunch (moved)".into();
            s.vault.put_event(e).unwrap();
        }
        cleis_app::outlook::read_outlook(a, cx);
    });
    until(cx, "the copy changed", |_| {
        in_outlook("Studio lunch (moved)")
    });
    app.update(cx, |a, cx| {
        a.delete_work(Some(eid), None, cx);
        cleis_app::outlook::read_outlook(a, cx);
    });
    until(cx, "the copy deleted", |_| {
        !in_outlook("Studio lunch (moved)")
    });
    let ev2 = cleis_core::work::Event {
        space: home,
        title: "Board meeting".into(),
        day: today + 4,
        end_day: today + 4,
        start: Some(10 * 60),
        end: Some(11 * 60),
        ..Default::default()
    };
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.vault.put_event(&ev2).unwrap();
            s.agenda.events.push(ev2.clone());
        }
        cleis_app::outlook::read_outlook(a, cx);
    });
    until(cx, "a second one written", |_| in_outlook("Board meeting"));
    // 16/12/2026: an event copied into Cleis when an account's calendar left is in that
    // account already: never written to one.
    let kept = cleis_core::work::Event {
        space: home,
        title: "Kept from Outlook".into(),
        day: today + 6,
        end_day: today + 6,
        kept: Some("ms:lea@example-studio.com:cal-gone".into()),
        ..Default::default()
    };
    let weekly = cleis_core::work::Event {
        space: home,
        title: "Weekly sync".into(),
        day: today + 6,
        end_day: today + 6,
        start: Some(9 * 60),
        end: Some(10 * 60),
        ..Default::default()
    };
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            for e in [&kept, &weekly] {
                s.vault.put_event(e).unwrap();
                s.agenda.events.push(e.clone());
            }
        }
        cleis_app::outlook::read_outlook(a, cx);
    });
    until(cx, "Weekly sync written", |_| in_outlook("Weekly sync"));
    assert!(!in_outlook("Kept from Outlook"));
    // One written before that (an account's event copied into My calendar, then written back
    // as a second event): its copy deleted, the Cleis event erased; the account's stays.
    let original = cleis_core::work::Event {
        id: cleis_app::outlook::event_id(&key_a, "orig-weekly"),
        outside: Some(cleis_core::outside::OutsideRef {
            calendar: key_a.clone(),
            id: "orig-weekly".into(),
            ..Default::default()
        }),
        ..weekly.clone()
    };
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.agenda.events.push(original.clone());
        }
        cleis_app::outlook::read_outlook(a, cx);
    });
    until(cx, "the second copy deleted", |_| {
        !in_outlook("Weekly sync")
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.agenda.events.iter().any(|e| e.id == weekly.id));
    });
    let seg = format!("set-acc-seg-{card}");
    reveal(cx, h, &seg);
    act(cx, h, |w, cx| w.within(seg.clone()).click("set-acc-ro", cx));
    app.update(cx, cleis_app::outlook::read_outlook);
    until(cx, "Read only: the copies taken back", |_| {
        !in_outlook("Board meeting")
    });
    assert_eq!(count(cx, "Board meeting"), 1, "kept in Cleis");
    // 16/12/2026: an account turned Off and signed in again (the vault's sign-in that asked for
    // the calendars too) stays Off, nothing asked.
    reveal(cx, h, &seg);
    act(cx, h, |w, cx| {
        w.within(seg.clone()).click("set-acc-off", cx)
    });
    let mode = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            cleis_app::screens::accounts::mode(
                &s.prefs.calendar,
                cleis_core::outside::Provider::Microsoft,
                "lea@example-studio.com",
            )
        })
    };
    assert_eq!(mode(cx), cleis_app::screens::accounts::Mode::Off);
    let token = st.token.lock().unwrap().clone();
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.agenda.use_for = None;
        }
        let api = a
            .cloud_hosts
            .of(cleis_app::cloud::Cloud::Microsoft)
            .api
            .clone();
        let g = cleis_app::cloud::Grant {
            token,
            account: "lea@example-studio.com".into(),
            expires: cleis_core::now() + 3600,
            ..Default::default()
        };
        cleis_app::outlook::adopt(a, cleis_core::outside::Provider::Microsoft, g, api, cx);
    });
    for _ in 0..40 {
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    assert_eq!(mode(cx), cleis_app::screens::accounts::Mode::Off);
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.agenda.use_for.is_none());
    });
}

/// Scenario (D-165): Settings › Calendar › Accounts › Connect an account › Google; the browser
/// comes back; the calendars are listed (the primary shown, one read only) and read: a Meet call
/// with my answer. Answered Yes, renamed, a new one with a Meet, deleted: each reaches Google.
/// Changed or cancelled in Google: Cleis follows. Its colour: one's own, then Default.
#[gpui_kit::test]
fn google_calendars_read_and_written(cx: &mut TestAppContext) {
    let (base, st) = fake_cloud();
    *st.email.lock().unwrap() = "lea@example-mail.com".into();
    *st.calendars.lock().unwrap() = vec![
        ("lea@example-mail.com".into(), "Léa".into(), true),
        (
            "fr#holiday@group.v.calendar.google.com".into(),
            "Holidays".into(),
            false,
        ),
    ];
    let today = cleis_app::screens::agenda::today();
    let at = |d: i64, h: u32| format!("{}T{h:02}:00:00Z", cleis_core::work::iso(d));
    st.events.lock().unwrap().insert(
        "lea@example-mail.com".into(),
        vec![serde_json::json!({
            "id": "g1", "etag": "\"1\"", "status": "confirmed", "summary": "Agency call",
            "start": {"dateTime": at(today + 1, 13)}, "end": {"dateTime": at(today + 1, 14)},
            "hangoutLink": "https://meet.google.com/abc-defg-hij",
            "organizer": {"email": "ana@example-agency.com", "displayName": "Ana Lopez"},
            "attendees": [
                {"email": "ana@example-agency.com", "organizer": true, "responseStatus": "accepted"},
                {"email": "lea@example-mail.com", "self": true, "responseStatus": "needsAction"}
            ]
        })],
    );
    st.events.lock().unwrap().insert(
        "fr#holiday@group.v.calendar.google.com".into(),
        vec![serde_json::json!({
            "id": "h1", "summary": "Christmas", "status": "confirmed",
            "start": {"date": cleis_core::work::iso(today + 5)},
            "end": {"date": cleis_core::work::iso(today + 6)},
        })],
    );
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    app.update(cx, |a, _| {
        a.cloud_hosts = cleis_app::cloud::CloudHosts::stand_in(&base)
    });
    cx.run_until_parked();
    unlock(cx, h);
    act(cx, h, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.settings_page = "Accounts";
        }
        cx.notify();
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("set-outlook-add", cx));
    // 17/12/2026: the sign-in dialog first, the browser on Continue.
    act(cx, h, |w, cx| w.click("set-connect-google", cx));
    assert!(
        window_has(cx, h, "cloud-vault"),
        "Sync my Private Data offered, unticked"
    );
    click_now(cx, h, "cloud-continue");
    account_browser(cx, &app, "auth/calendar.events");
    let key = "g:lea@example-mail.com:lea@example-mail.com".to_owned();
    let hol = "g:lea@example-mail.com:fr#holiday@group.v.calendar.google.com".to_owned();
    let local = |cx: &mut TestAppContext, title: &str| {
        let title = title.to_owned();
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.agenda.events.iter().find(|e| e.title == title).cloned(),
            _ => None,
        })
    };
    until(cx, "the call read", |cx| local(cx, "Agency call").is_some());
    // Asked before the sign-in: no "Use it for" after it.
    assert!(!window_has(cx, h, "use-for"));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let cal = |k: &str| {
            s.prefs
                .calendar
                .outside
                .iter()
                .find(|c| c.key == k)
                .cloned()
                .unwrap()
        };
        let (a_, b_) = (cal(&key), cal(&hol));
        assert!(a_.shown && a_.writable() && a_.is_default() && a_.meetings());
        assert!(!b_.shown && !b_.writable());
    });
    let m = local(cx, "Agency call").unwrap();
    let r = m.outside.clone().unwrap();
    assert_eq!(
        r.join.as_deref(),
        Some("https://meet.google.com/abc-defg-hij")
    );
    assert_eq!(r.answer.as_deref(), Some("none"));
    assert_eq!(r.organizer.as_deref(), Some("Ana Lopez"));
    assert_eq!(m.id, cleis_app::outlook::event_id(&key, "g1"));
    // The read-only calendar is read even hidden; its all-day event keeps its day.
    until(cx, "the holiday read", |cx| {
        local(cx, "Christmas").is_some()
    });
    let x = local(cx, "Christmas").unwrap();
    assert_eq!((x.day, x.end_day, x.start), (today + 5, today + 5, None));

    // Yes: my line among the guests changed in Google.
    app.update(cx, |a, cx| a.answer_outside(m.id, "accepted", cx));
    until(cx, "the answer sent", |_| {
        st.answers
            .lock()
            .unwrap()
            .iter()
            .any(|(id, v)| id == "g1" && v == "accepted")
    });
    // Renamed in Cleis: Google follows.
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            let e = s.agenda.events.iter_mut().find(|e| e.id == m.id).unwrap();
            e.title = "Agency call (moved)".into();
            let e = e.clone();
            s.vault.put_event(&e).unwrap();
        }
        cleis_app::outlook::read_accounts(a, cx);
    });
    until(cx, "the change sent", |_| {
        st.events.lock().unwrap()["lea@example-mail.com"]
            .iter()
            .any(|e| e["summary"] == "Agency call (moved)")
    });
    // A new event with a Meet.
    let home = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.vault.home_space(),
        _ => panic!(),
    });
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            let e = cleis_core::work::Event {
                space: home,
                title: "Mood board".into(),
                day: today + 2,
                end_day: today + 2,
                start: Some(10 * 60),
                end: Some(11 * 60),
                outside: Some(cleis_core::outside::OutsideRef {
                    calendar: key.clone(),
                    teams: true,
                    ..Default::default()
                }),
                ..Default::default()
            };
            s.vault.put_event(&e).unwrap();
            s.agenda.events.push(e);
        }
        cleis_app::outlook::read_accounts(a, cx);
    });
    until(cx, "the new event in Google, with its Meet", |cx| {
        local(cx, "Mood board").is_some_and(|e| {
            e.outside.as_ref().is_some_and(|r| {
                !r.id.is_empty()
                    && r.join
                        .as_deref()
                        .is_some_and(|j| j.starts_with("https://meet.google.com/"))
                    && e.id == cleis_app::outlook::event_id(&key, &r.id)
            })
        })
    });
    // 21/12/2026 (D-306): an event already made in Google by another computer, or whose
    // answer was lost: found by its id, changed, never made twice.
    let brief = cleis_core::work::Event {
        space: home,
        title: "Brief".into(),
        day: today + 3,
        end_day: today + 3,
        start: Some(9 * 60),
        end: Some(10 * 60),
        outside: Some(cleis_core::outside::OutsideRef {
            calendar: key.clone(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let gid = cleis_core::ics::google_id(&cleis_app::outlook::event_tx(brief.id)).unwrap();
    st.events
        .lock()
        .unwrap()
        .get_mut("lea@example-mail.com")
        .unwrap()
        .push(serde_json::json!({
            "id": gid, "summary": "Brief (old)", "etag": "\"e0\"",
            "start": {"dateTime": "2026-01-01T09:00:00Z"},
            "end": {"dateTime": "2026-01-01T10:00:00Z"},
            "organizer": {"self": true}
        }));
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.vault.put_event(&brief).unwrap();
            s.agenda.events.push(brief.clone());
        }
        cleis_app::outlook::read_accounts(a, cx);
    });
    until(cx, "the event found again, changed", |cx| {
        local(cx, "Brief").is_some_and(|e| e.outside.as_ref().is_some_and(|r| r.id == gid))
    });
    {
        let all = st.events.lock().unwrap();
        let copies: Vec<_> = all["lea@example-mail.com"]
            .iter()
            .filter(|e| {
                e["summary"]
                    .as_str()
                    .is_some_and(|t| t.starts_with("Brief"))
            })
            .collect();
        assert_eq!(copies.len(), 1, "one copy in Google");
        assert_eq!(copies[0]["summary"], "Brief");
    }
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let n = s
            .agenda
            .events
            .iter()
            .filter(|e| e.title.starts_with("Brief"))
            .count();
        assert_eq!(n, 1, "one in Cleis");
    });
    // Deleted in Cleis: gone from Google.
    let mood = local(cx, "Mood board").unwrap();
    app.update(cx, |a, cx| {
        a.delete_work(Some(mood.id), None, cx);
        cleis_app::outlook::read_accounts(a, cx);
    });
    until(cx, "the deletion sent", |_| {
        !st.events.lock().unwrap()["lea@example-mail.com"]
            .iter()
            .any(|e| e["summary"] == "Mood board")
    });
    // Cancelled in Google: gone from Cleis.
    st.events
        .lock()
        .unwrap()
        .get_mut("lea@example-mail.com")
        .unwrap()[0]["status"] = "cancelled".into();
    app.update(cx, cleis_app::outlook::read_accounts);
    until(cx, "the cancellation read", |cx| {
        local(cx, "Agency call (moved)").is_none()
    });
    // Its colour: one's own from the wheel, then Default (none).
    app.update(cx, |a, cx| {
        a.set_outside_colour(
            &key,
            cleis_core::work::Colour::None,
            Some("#d9a05b".into()),
            cx,
        )
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s
            .prefs
            .calendar
            .outside
            .iter()
            .find(|c| c.key == key)
            .unwrap();
        assert_eq!(c.own.as_deref(), Some("#d9a05b"));
    });
    app.update(cx, |a, cx| {
        a.set_outside_colour(&key, cleis_core::work::Colour::None, None, cx)
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s
            .prefs
            .calendar
            .outside
            .iter()
            .find(|c| c.key == key)
            .unwrap();
        assert!(c.own.is_none() && c.colour == cleis_core::work::Colour::None);
    });
    // Disconnected (mockup 74h: asked first, saying what stays): its calendars and their
    // events leave.
    act(cx, h, |w, cx| w.click("set-Accounts", cx));
    let card = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        cleis_app::screens::accounts::cards(s)
            .iter()
            .position(|c| c.address == "lea@example-mail.com")
            .expect("Lea's Google account")
    });
    let off = format!("set-outlook-off-{card}");
    reveal(cx, h, &off);
    act(cx, h, |w, cx| w.click(off.clone(), cx));
    assert!(window_has(cx, h, "confirm-ok"));
    act(cx, h, |w, cx| w.click("confirm-ok", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(
            !s.prefs
                .calendar
                .outside
                .iter()
                .any(|c| c.key == key || c.key == hol)
        );
        // D-250, Copy into Cleis calendar (on for a new account): its events stay, as Cleis's.
        let kept = s
            .agenda
            .events
            .iter()
            .find(|e| e.title == "Christmas")
            .unwrap();
        assert!(kept.outside.is_none());
    });
}

/// Scenario (D-172): a vault made on this computer, then a place that already holds another
/// vault. Nothing made here: the place's vault is taken at once and opened with its password.
/// Items made here: merged (the same ones replaced by this computer's), opened at once.
#[gpui_kit::test]
fn a_place_holding_another_vault(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    // The account's vault, made on another computer.
    let online_dir = dir.path().join("online");
    std::fs::create_dir_all(&online_dir).unwrap();
    // This computer: an empty vault of its own.
    let path = dir.path().join("mine/vault.cleis");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    cleis_app::demo::create(&online_dir.join("vault.cleis")).unwrap();
    let online_items = {
        let v = cleis_store::LockedVault::open(&online_dir.join("vault.cleis"))
            .unwrap()
            .unlock(cleis_app::demo::PASSWORD)
            .unwrap();
        v.entries().unwrap().len()
    };
    cleis_store::Vault::create(
        &path,
        cleis_app::demo::PASSWORD,
        seamline_crypto::KdfParams::insecure_for_tests(),
    )
    .unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    unlock(cx, h);
    cx.run_until_parked();
    app.update(cx, |a, cx| {
        a.set_sync_folder(&online_dir, cleis_app::sync::Provider::Folder, cx)
    });
    until(cx, "the place's vault taken, its password asked", |cx| {
        app.read_with(
            cx,
            |a, _| matches!(&a.phase, Phase::Unlock(u) if u.error.is_some()),
        )
    });
    unlock(cx, h);
    until(cx, "open with the account's items", |cx| {
        app.read_with(
            cx,
            |a, _| matches!(&a.phase, Phase::Main(s) if s.entries.len() == online_items),
        )
    });
    // Synced with the place from now on.
    app.update(cx, |a, cx| a.sync_now(cx));
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.sync.last_error.is_none(), "{:?}", s.sync.last_error);
    });

    // Another computer with items of its own: asked, merged replacing the same ones.
    let path2 = dir.path().join("other/vault.cleis");
    std::fs::create_dir_all(path2.parent().unwrap()).unwrap();
    {
        let v = cleis_store::Vault::create(
            &path2,
            cleis_app::demo::PASSWORD,
            seamline_crypto::KdfParams::insecure_for_tests(),
        )
        .unwrap();
        v.put_entry(&cleis_core::Entry::new(v.home_space(), "Made here"))
            .unwrap();
    }
    let (h2, app2) = open(cx, &path2);
    cx.run_until_parked();
    unlock(cx, h2);
    cx.run_until_parked();
    app2.update(cx, |a, cx| {
        a.set_sync_folder(&online_dir, cleis_app::sync::Provider::Folder, cx)
    });
    cx.run_until_parked();
    assert!(window_has(cx, h2, "other-vault"), "asked what to do");
    act(cx, h2, |w, cx| w.click("ov-replace", cx));
    act(cx, h2, |w, cx| {
        w.click("ov-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.click("ov-go", cx);
    });
    until(cx, "merged and open", |cx| {
        app2.read_with(
            cx,
            |a, _| matches!(&a.phase, Phase::Main(s) if s.entries.len() == online_items + 1),
        )
    });
    // A dated backup of what was here.
    assert!(!cleis_app::sync::backups(&path2).is_empty());
}

/// D-174: a NAS's WebDAV server for the tests: HTTPS with a certificate of its own, Basic
/// sign-in, files with ETags (If-Match / If-None-Match), PROPFIND on the folder.
/// The NAS's files: path → (version, content).
type DavFiles = Arc<Mutex<HashMap<String, (u32, Vec<u8>)>>>;

/// Mockups 69c, 69c2 (D-236): a shared sync kept in an account everybody signs in to, by the
/// web: made in OneDrive's app folder, found there by a second vault, and one in Google Drive.
#[gpui_kit::test]
fn shared_sync_in_an_account(cx: &mut TestAppContext) {
    let (base, st) = fake_cloud();
    let hosts = cleis_app::cloud::CloudHosts::stand_in(&base);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    app.update(cx, |a, _| a.cloud_hosts = hosts.clone());
    cx.run_until_parked();
    unlock(cx, h);
    settings_sync(cx, h);
    let session = |cx: &mut TestAppContext, app: &Entity<CleisApp>| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => (
                s.org.as_ref().map(|o| (o.m.key(), o.error.clone())),
                s.join.error.clone(),
            ),
            _ => panic!("not unlocked"),
        })
    };
    let made = |cx: &mut TestAppContext, app: &Entity<CleisApp>, n: usize| {
        for _ in 0..100 {
            cx.run_until_parked();
            let count = app.read_with(cx, |a, _| match &a.phase {
                Phase::Main(s) => s.all_orgs().count(),
                _ => 0,
            });
            if count >= n {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("no shared sync: {:?}", session(cx, app).1);
    };
    for (i, (item, word, cloud)) in [
        ("shared-new-onedrive", "onedrive://", "OneDrive"),
        ("shared-new-gdrive", "gdrive://", "Google Drive"),
    ]
    .into_iter()
    .enumerate()
    {
        act(cx, h, |w, cx| w.click("shared-sync-new", cx));
        // The account's sign-in, as for the vault's place; then the dialog of the shared sync.
        sign_in_with(cx, h, &app, item);
        cx.run_until_parked();
        assert!(window_has(cx, h, "shared-form"), "{cloud}");
        app.read_with(cx, |a, _| {
            assert!(a.cloud.is_none() && a.cloud_shared.is_none());
            let Phase::Main(s) = &a.phase else { panic!() };
            assert!(s.sync.place.is_none(), "not the vault's place");
        });
        let folder = app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => {
                s.spaces
                    .iter()
                    .find(|x| !x.for_contacts && !s.is_org_space(x.id))
                    .unwrap()
                    .id
            }
            _ => panic!(),
        });
        let tick = format!("shared-folder-{folder}");
        act(cx, h, |w, cx| {
            w.click("shared-name", cx);
            w.input(&format!("Studio share {i}"), cx);
            w.click(tick, cx);
        });
        act(cx, h, |w, cx| w.click("shared-go", cx));
        made(cx, &app, i + 1);
        let (org, err) = session(cx, &app);
        assert!(err.is_none(), "{err:?}");
        let key = app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s
                .all_orgs()
                .find(|o| o.m.name == format!("Studio share {i}"))
                .map(|o| (o.m.key(), o.local.folder.clone().unwrap()))
                .unwrap(),
            _ => panic!(),
        });
        assert!(key.1.display().to_string().starts_with(word), "{:?}", key.1);
        assert!(org.is_some());
        for _ in 0..4 {
            app.update(cx, |a, cx| {
                a.in_org(&key.0, |a| a.org_sync(None, cx));
            });
            cx.run_until_parked();
        }
        // The files are flat at the place, under the shared sync's folder.
        let dir_name = format!("Studio_share_{i}");
        if i == 0 {
            let files = st.onedrive.lock().unwrap();
            let own: Vec<&String> = files
                .keys()
                .filter(|k| k.starts_with(&format!("Cleis-share/{dir_name}/")))
                .collect();
            assert!(
                own.iter().any(|k| k.ends_with("/cleis-org.json")),
                "{own:?}"
            );
            assert!(own.iter().any(|k| k.contains("ops~")), "{own:?}");
        } else {
            let files = st.gdrive.lock().unwrap();
            let pre = format!("Cleis-share-{dir_name}-");
            let own: Vec<&String> = files.keys().filter(|k| k.starts_with(&pre)).collect();
            assert!(own.iter().any(|k| k.ends_with("cleis-org.json")), "{own:?}");
            assert!(own.iter().any(|k| k.contains("ops~")), "{own:?}");
        }
        // The folder's items are carried to its copy.
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let o = s.all_orgs().find(|o| o.m.key() == key.0).unwrap();
            assert!(o.error.is_none(), "{:?}", o.error);
            let c = cleis_app::screens::shared_sync::shared_of(s, &key.0).unwrap();
            let there = c.spaces[0].1.expect("copy made");
            let n = s.entries.iter().filter(|e| e.space == folder).count();
            assert!(n > 0);
            assert_eq!(s.entries.iter().filter(|e| e.space == there).count(), n);
        });
        settings_sync(cx, h);
    }
    // Join, on another vault: the same account signed in to, the shared sync found there.
    let path2 = dir.path().join("hugo.cleis");
    cleis_app::demo::create(&path2).unwrap();
    let (h2, hugo) = open(cx, &path2);
    hugo.update(cx, |a, _| a.cloud_hosts = hosts.clone());
    cx.run_until_parked();
    unlock(cx, h2);
    settings_sync(cx, h2);
    act(cx, h2, |w, cx| w.click("shared-sync-join", cx));
    sign_in_with(cx, h2, &hugo, "shared-join-onedrive");
    for _ in 0..40 {
        cx.run_until_parked();
        if hugo.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.join.remote.is_some(),
            _ => false,
        }) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    hugo.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let r = s.join.remote.as_ref().expect("found in the account");
        match r.place.as_ref().unwrap() {
            cleis_app::remote::RemotePlace::OneDrive { path, .. } => {
                assert_eq!(path, "Cleis-share/Studio_share_0")
            }
            p => panic!("{p:?}"),
        }
        assert!(matches!(
            s.settings_page,
            "Organization" | "Add an organization"
        ));
    });
}

/// Mockup 69d (D-237): an organization's contacts kept in an Outlook mailbox: connected from
/// Settings › Contacts, a folder linked, then both ways (made, changed, deleted).
#[gpui_kit::test]
fn organization_contacts_in_a_mailbox(cx: &mut TestAppContext) {
    let (base, st) = fake_cloud();
    let hosts = cleis_app::cloud::CloudHosts::stand_in(&base);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    app.update(cx, |a, _| a.cloud_hosts = hosts.clone());
    cx.run_until_parked();
    unlock(cx, h);
    let wait =
        |cx: &mut TestAppContext, what: &str, f: &dyn Fn(&cleis_app::app::Session) -> bool| {
            for _ in 0..100 {
                cx.run_until_parked();
                if app.read_with(cx, |a, _| match &a.phase {
                    Phase::Main(s) => f(s),
                    _ => false,
                }) {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            panic!("{what}");
        };
    // An organization in a shared folder (no server needed), with a contacts folder.
    let shared = dir.path().join("Share");
    std::fs::create_dir_all(&shared).unwrap();
    h.update(cx, |_, window, cx| {
        app.update(cx, |a, cx| {
            a.open_shared_form(
                cleis_app::screens::shared_sync::SharePlace::Folder(shared.clone()),
                window,
                cx,
            )
        })
    })
    .unwrap();
    act(cx, h, |w, cx| {
        w.click("shared-name", cx);
        w.input("Example Studio", cx);
        w.click("shared-go", cx);
    });
    wait(cx, "organization", &|s| s.org.is_some());
    let org_sync = |cx: &mut TestAppContext| {
        for _ in 0..4 {
            app.update(cx, |a, cx| a.org_sync(None, cx));
            cx.run_until_parked();
        }
    };
    org_sync(cx);
    let clients = app
        .update(cx, |a, cx| {
            a.org_new_contacts_space("Clients".into(), false, cx)
        })
        .unwrap();
    org_sync(cx);
    let lea = app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let mut c = cleis_core::Contact::new(clients);
        c.given = "Lea".into();
        c.family = "Martin".into();
        c.emails.push(cleis_core::contact::Labeled::new(
            "Work",
            "lea@example-studio.com".into(),
        ));
        s.vault.put_contact(&c).unwrap();
        cleis_app::sync::reload(s).unwrap();
        c.id
    });
    // Settings › Example Studio › Contacts: Connect a mailbox › Microsoft (Outlook).
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.tab = cleis_app::app::Tab::Settings;
            s.settings_page = cleis_app::screens::org_contacts::ORG_CONTACTS;
        }
        cx.notify();
    });
    act(cx, h, |_, _| {});
    act(cx, h, |w, cx| w.click("mbox-connect", cx));
    // Mockup 88c: what the mailbox is used for, before the browser: the organization's
    // contacts (Read and write), invitations, and two shared mailboxes.
    act(cx, h, |w, cx| w.click("mbox-microsoft", cx));
    assert!(window_has(cx, h, "mbox-ask"));
    assert!(
        !window_has(cx, h, "mbox-ask-addr-0"),
        "no box while unticked"
    );
    act(cx, h, |w, cx| w.click("mbox-ask-shared", cx));
    act(cx, h, |w, cx| {
        w.click("mbox-ask-addr-0", cx);
        w.input("equipe@example-studio.com", cx);
    });
    act(cx, h, |w, cx| w.click("mbox-ask-add", cx));
    act(cx, h, |w, cx| {
        w.click("mbox-ask-addr-1", cx);
        w.input("compta@example-studio.com", cx);
    });
    click_now(cx, h, "mbox-ask-continue");
    account_browser(cx, &app, "Contacts.ReadWrite");
    std::thread::sleep(std::time::Duration::from_millis(50));
    wait(cx, "mailbox kept", &|s| {
        s.org.as_ref().is_some_and(|o| !o.hidden.is_empty())
            && s.vault.mailboxes().is_ok_and(|m| !m.is_empty())
    });
    act(cx, h, |_, _| {});
    assert!(window_has(cx, h, "mbox-account"));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        // The admins' space is never listed with the folders.
        assert!(!s.spaces.iter().any(|x| x.admin));
        let m = cleis_app::mailbox::of_shown(s).unwrap();
        assert_eq!(m.shared, "equipe@example-studio.com");
        assert_eq!(m.shared_more, vec!["compta@example-studio.com".to_string()]);
        assert!(m.write && m.invites && m.contacts_on);
    });
    // Every folder of the organization linked at once (Clients made in the first shared
    // mailbox), Lea sent there.
    let sent = |st: &Cloud| {
        st.ocontacts
            .lock()
            .unwrap()
            .iter()
            .any(|(f, v)| f == "f1" && v["givenName"] == "Lea")
    };
    for _ in 0..100 {
        cx.run_until_parked();
        if sent(&st) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(sent(&st), "{:?}", st.ocontacts.lock().unwrap());
    assert_eq!(st.ofolders.lock().unwrap()[0].1, "Clients");
    assert!(
        st.users
            .lock()
            .unwrap()
            .iter()
            .all(|u| u == "equipe@example-studio.com"),
        "the first shared mailbox only"
    );
    // Mockup 88d: an invitation sent from the mailbox.
    app.update(cx, |a, cx| {
        a.invite_send(
            "hugo@example-studio.com".into(),
            "You are invited".into(),
            "Code".into(),
            cx,
        )
    });
    for _ in 0..100 {
        cx.run_until_parked();
        if !st.sent.lock().unwrap().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    {
        let sent = st.sent.lock().unwrap();
        assert_eq!(sent[0].0, "equipe@example-studio.com");
        assert_eq!(
            sent[0].1["message"]["toRecipients"][0]["emailAddress"]["address"],
            "hugo@example-studio.com"
        );
    }
    wait(cx, "synced", &|s| !s.mailbox.busy);
    let sync = |cx: &mut TestAppContext| {
        app.update(cx, |a, cx| a.mailbox_sync(cx));
        wait(cx, "synced", &|s| !s.mailbox.busy);
    };
    // Made in Outlook: it comes to Cleis.
    st.ocontacts.lock().unwrap().push((
        "f1".into(),
        serde_json::json!({"id": "z1", "changeKey": "z", "givenName": "Zoe", "surname": "Petit",
            "lastModifiedDateTime": "2026-12-09T10:00:00Z"}),
    ));
    sync(cx);
    let zoe = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.contacts
            .iter()
            .find(|c| c.given == "Zoe" && c.space == clients)
            .expect("from Outlook")
            .id
    });
    // Changed in Outlook: taken here.
    {
        let mut all = st.ocontacts.lock().unwrap();
        let v = &mut all
            .iter_mut()
            .find(|(_, v)| v["givenName"] == "Lea")
            .unwrap()
            .1;
        v["jobTitle"] = serde_json::json!("Producer");
        v["changeKey"] = serde_json::json!("k2");
    }
    sync(cx);
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s.contacts.iter().find(|c| c.id == lea).unwrap();
        assert_eq!(c.job_title, "Producer");
    });
    // Changed here: sent; deleted here: deleted in Outlook.
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let mut c = s.contacts.iter().find(|c| c.id == lea).unwrap().clone();
        c.company = "Example Studio".into();
        c.updated = cleis_core::now() + 5;
        s.vault.put_contact(&c).unwrap();
        s.vault.delete_contact(zoe).unwrap();
        cleis_app::sync::reload(s).unwrap();
    });
    sync(cx);
    {
        let all = st.ocontacts.lock().unwrap();
        assert!(
            all.iter()
                .any(|(_, v)| v["companyName"] == "Example Studio"),
            "{all:?}"
        );
        assert!(!all.iter().any(|(_, v)| v["givenName"] == "Zoe"), "{all:?}");
    }
    // Changed on both sides between two syncs: the last change wins (Cleis here), the other
    // kept in the contact's History, from where it can be used again.
    {
        let mut all = st.ocontacts.lock().unwrap();
        let v = &mut all
            .iter_mut()
            .find(|(_, v)| v["givenName"] == "Lea")
            .unwrap()
            .1;
        v["jobTitle"] = serde_json::json!("Director (Outlook)");
        v["changeKey"] = serde_json::json!("k9");
    }
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let mut c = s.contacts.iter().find(|c| c.id == lea).unwrap().clone();
        c.job_title = "Director (Cleis)".into();
        c.updated = cleis_core::now() + 10;
        s.vault.put_contact(&c).unwrap();
        cleis_app::sync::reload(s).unwrap();
    });
    sync(cx);
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s.contacts.iter().find(|c| c.id == lea).unwrap();
        assert_eq!(c.job_title, "Director (Cleis)");
        assert_eq!(c.versions[0].from, "Outlook");
        assert_eq!(c.versions[0].fields.job_title, "Director (Outlook)");
    });
    assert!(
        st.ocontacts
            .lock()
            .unwrap()
            .iter()
            .any(|(_, v)| v["jobTitle"] == "Director (Cleis)")
    );
    app.update(cx, |a, cx| a.use_contact_version(lea, 0, cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s.contacts.iter().find(|c| c.id == lea).unwrap();
        assert_eq!(c.job_title, "Director (Outlook)");
        assert_eq!(c.versions[0].from, "Cleis");
    });
    // Deleted in Outlook: to the trash here.
    st.ocontacts.lock().unwrap().clear();
    sync(cx);
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.contacts.iter().any(|c| c.id == lea));
    });
}

fn fake_webdav() -> (String, DavFiles) {
    let files: DavFiles = Arc::default();
    let cert = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    let der = cert.cert.der().clone();
    let key = rustls::pki_types::PrivateKeyDer::try_from(cert.signing_key.serialize_der()).unwrap();
    let config = Arc::new(
        rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![der], key)
        .unwrap(),
    );
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let f2 = files.clone();
    std::thread::spawn(move || {
        for stream in l.incoming() {
            let Ok(tcp) = stream else { continue };
            let (config, files) = (config.clone(), f2.clone());
            std::thread::spawn(move || {
                let conn = rustls::ServerConnection::new(config).unwrap();
                let mut tls = rustls::StreamOwned::new(conn, tcp);
                let mut r = BufReader::new(&mut tls);
                let mut line = String::new();
                if r.read_line(&mut line).is_err() {
                    return;
                }
                let mut parts = line.split_whitespace();
                let method = parts.next().unwrap_or("").to_owned();
                let path = unpct(parts.next().unwrap_or(""));
                let mut headers: HashMap<String, String> = HashMap::new();
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).is_err() || h.trim().is_empty() {
                        break;
                    }
                    if let Some((k, v)) = h.trim_end().split_once(':') {
                        headers.insert(k.to_ascii_lowercase(), v.trim().to_owned());
                    }
                }
                let len: usize = headers
                    .get("content-length")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
                let mut body = vec![0u8; len];
                let _ = r.read_exact(&mut body);
                drop(r);
                let send = |tls: &mut rustls::StreamOwned<
                    rustls::ServerConnection,
                    std::net::TcpStream,
                >,
                            status: u16,
                            etag: Option<String>,
                            body: &[u8]| {
                    let mut head =
                        format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\n", body.len());
                    if let Some(e) = etag {
                        head.push_str(&format!("ETag: {e}\r\n"));
                    }
                    head.push_str("Connection: close\r\n\r\n");
                    let _ = tls.write_all(head.as_bytes());
                    if method != "HEAD" {
                        let _ = tls.write_all(body);
                    }
                    let _ = tls.flush();
                    tls.conn.send_close_notify();
                    let _ = tls.flush();
                };
                // Basic lea:nas-pass.
                let good = format!("Basic {}", data_encoding::BASE64.encode(b"lea:nas-pass"));
                if headers.get("authorization") != Some(&good) {
                    return send(&mut tls, 401, None, b"");
                }
                let mut files = files.lock().unwrap();
                match method.as_str() {
                    // Mockup 69c: a folder's names (depth 1), folders made by MKCOL.
                    "PROPFIND" if headers.get("depth").map(String::as_str) == Some("1") => {
                        let dir = format!("{}/", path.trim_end_matches('/'));
                        let mut names: Vec<String> = files
                            .keys()
                            .filter_map(|k| k.strip_prefix(&dir))
                            .filter_map(|rest| rest.split('/').next())
                            .filter(|n| !n.is_empty())
                            .map(str::to_owned)
                            .collect();
                        names.sort();
                        names.dedup();
                        if names.is_empty() && dir != "/home/Cleis/" {
                            return send(&mut tls, 404, None, b"");
                        }
                        let mut xml = format!(
                            "<d:multistatus xmlns:d=\"DAV:\"><d:response><d:href>{dir}</d:href></d:response>"
                        );
                        for n in names {
                            xml.push_str(&format!(
                                "<d:response><d:href>{dir}{}</d:href></d:response>",
                                n.replace(' ', "%20")
                            ));
                        }
                        xml.push_str("</d:multistatus>");
                        send(&mut tls, 207, None, xml.as_bytes())
                    }
                    "PROPFIND" if path.trim_end_matches('/') == "/home/Cleis" => {
                        send(&mut tls, 207, None, b"<multistatus/>")
                    }
                    "PROPFIND" => send(&mut tls, 404, None, b""),
                    "MKCOL" => {
                        files.insert(format!("{}/", path.trim_end_matches('/')), (0, vec![]));
                        send(&mut tls, 201, None, b"")
                    }
                    "GET" | "HEAD" => match files.get(&path) {
                        Some((v, b)) => {
                            let b = b.clone();
                            send(&mut tls, 200, Some(format!("\"v{v}\"")), &b)
                        }
                        None => send(&mut tls, 404, None, b""),
                    },
                    "PUT" => {
                        let now = files.get(&path).map(|(v, _)| format!("\"v{v}\""));
                        let fine =
                            match (headers.get("if-match"), headers.get("if-none-match"), &now) {
                                (Some(m), _, Some(n)) => m == n,
                                (Some(_), _, None) => false,
                                (None, Some(_), Some(_)) => false,
                                _ => true,
                            };
                        if !fine {
                            return send(&mut tls, 412, None, b"");
                        }
                        // A file in a folder not made: 409, as a real WebDAV server.
                        let parent = path.rsplit_once('/').map(|x| x.0).unwrap_or_default();
                        if parent != "/home/Cleis" && !files.contains_key(&format!("{parent}/")) {
                            return send(&mut tls, 409, None, b"");
                        }
                        let v = files.get(&path).map_or(1, |(v, _)| v + 1);
                        files.insert(path, (v, body));
                        send(&mut tls, 201, Some(format!("\"v{v}\"")), b"")
                    }
                    "DELETE" => {
                        files.remove(&path);
                        send(&mut tls, 204, None, b"")
                    }
                    _ => send(&mut tls, 405, None, b""),
                }
            });
        }
    });
    (
        format!("https://127.0.0.1:{}/home/Cleis", addr.port()),
        files,
    )
}

/// Mockups 69c, 69c2 (D-236): shared syncs kept on a NAS (WebDAV): two made from one vault
/// (folders made on the NAS), then Join on another vault lists them to choose one.
#[gpui_kit::test]
fn shared_sync_on_a_nas(cx: &mut TestAppContext) {
    let (url, files) = fake_webdav();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    unlock(cx, h);
    let connect = |cx: &mut TestAppContext, h: WindowHandle<Root>, app: &Entity<CleisApp>| {
        let u = url.clone();
        act(cx, h, move |w, cx| {
            w.click("dav-url", cx);
            w.press("ctrl-a", cx);
            w.input(&u, cx);
            w.click("dav-user", cx);
            w.input("lea", cx);
            w.click("dav-pass", cx);
            w.input("nas-pass", cx);
        });
        act(cx, h, |w, cx| w.click("place-connect", cx));
        until(cx, "the certificate shown", |cx| {
            window_has(cx, h, "dav-found-https")
        });
        act(cx, h, |w, cx| w.click("place-connect", cx));
        until(cx, "the place checked", |cx| {
            app.read_with(
                cx,
                |a, _| matches!(&a.phase, Phase::Main(s) if s.place.is_none()),
            )
        });
    };
    for name in ["Studio share", "Clients share"] {
        settings_sync(cx, h);
        act(cx, h, |w, cx| w.click("shared-sync-new", cx));
        act(cx, h, |w, cx| w.click("shared-new-nas", cx));
        assert!(window_has(cx, h, "dav-file"));
        connect(cx, h, &app);
        assert!(window_has(cx, h, "shared-form"));
        act(cx, h, |w, cx| {
            w.click("shared-name", cx);
            w.input(name, cx);
            w.click("shared-go", cx);
        });
        let org_file = format!(
            "/home/Cleis/Cleis-share/{}/cleis-org.json",
            name.replace(' ', "_")
        );
        until(cx, "the shared sync on the NAS", |_| {
            files.lock().unwrap().contains_key(&org_file)
        });
        until(cx, "joined", |cx| {
            app.read_with(cx, |a, _| match &a.phase {
                Phase::Main(s) => s.all_orgs().any(|o| o.m.name == name),
                _ => false,
            })
        });
    }
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let o = s.all_orgs().find(|o| o.m.name == "Studio share").unwrap();
        let place = o.local.folder.as_ref().unwrap().display().to_string();
        assert!(place.starts_with("webdav://127.0.0.1:"), "{place}");
    });
    // Another vault: Join › NAS, the same place: both are listed.
    let path2 = dir.path().join("hugo.cleis");
    cleis_app::demo::create(&path2).unwrap();
    let (h2, hugo) = open(cx, &path2);
    cx.run_until_parked();
    unlock(cx, h2);
    settings_sync(cx, h2);
    act(cx, h2, |w, cx| w.click("shared-sync-join", cx));
    act(cx, h2, |w, cx| w.click("shared-join-nas", cx));
    connect(cx, h2, &hugo);
    until(cx, "the shared syncs listed", |cx| {
        window_has(cx, h2, "shared-choose")
    });
    hugo.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let (_, _, list) = s.shared.choose.as_ref().unwrap();
        assert_eq!(
            list,
            &vec!["Clients_share".to_owned(), "Studio_share".to_owned()]
        );
    });
    act(cx, h2, |w, cx| w.click("shared-choose-1", cx));
    hugo.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.shared.choose.is_none());
        let r = s.join.remote.as_ref().expect("the place to join");
        match r.place.as_ref().unwrap() {
            cleis_app::remote::RemotePlace::WebDav { path, .. } => {
                assert_eq!(path, "Cleis-share/Studio_share")
            }
            p => panic!("{p:?}"),
        }
    });
}

/// Scenario (D-174): Settings › Sync & backups › Add a place › NAS (WebDAV): the NAS's address,
/// user and password; Connect shows its certificate, Connect again trusts it; the vault and the
/// Library's pieces go there and sync; a wrong password is said.
#[gpui_kit::test]
fn a_nas_by_webdav(cx: &mut TestAppContext) {
    let (url, files) = fake_webdav();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    unlock(cx, h);
    let file = cleis_core::PageId::new();
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let space = s.vault.home_space();
        let key = s.vault.blob_key(space).unwrap();
        let sealed = key.seal(file, 0, b"a scan").unwrap();
        s.vault.put_sealed_blob(space, file, 0, &sealed).unwrap();
    });
    settings_sync(cx, h);
    act(cx, h, |w, cx| w.click("place-add", cx));
    act(cx, h, |w, cx| w.click("add-webdav", cx));
    let fill = |cx: &mut TestAppContext, pass: &'static str| {
        let u = url.clone();
        act(cx, h, move |w, cx| {
            w.click("dav-url", cx);
            w.press("ctrl-a", cx);
            w.input(&u, cx);
            w.click("dav-user", cx);
            w.press("ctrl-a", cx);
            w.input("lea", cx);
            w.click("dav-pass", cx);
            w.press("ctrl-a", cx);
            w.input(pass, cx);
        });
    };
    fill(cx, "wrong");
    act(cx, h, |w, cx| w.click("place-connect", cx));
    until(cx, "the certificate shown", |cx| {
        window_has(cx, h, "dav-found-https")
    });
    act(cx, h, |w, cx| w.click("place-connect", cx));
    until(cx, "the password refused", |cx| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.place.as_ref().is_some_and(|d| d.error.is_some()),
            _ => false,
        })
    });
    fill(cx, "nas-pass");
    act(cx, h, |w, cx| w.click("place-connect", cx));
    until(cx, "the vault and its piece on the NAS", |_| {
        let f = files.lock().unwrap();
        f.contains_key("/home/Cleis/demo.cleis")
            && f.keys()
                .any(|k| k.starts_with(&format!("/home/Cleis/demo.f.{file}.0.")))
    });
    until(cx, "synced", |cx| {
        app.read_with(cx, |a, _| {
            matches!(&a.phase, Phase::Main(s) if s.sync.provider == cleis_app::sync::Provider::WebDav
                && !s.sync.busy && s.sync.last_sync.is_some() && s.sync.last_error.is_none())
        })
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let r = s.sync.remote.as_ref().unwrap();
        assert!(
            matches!(r, cleis_app::remote::RemotePlace::WebDav { cert, .. } if cert.len() == 64)
        );
        // The password is sealed in the vault, never in the settings beside it.
        let conf = std::fs::read_to_string(cleis_app::sync::config_path(&path)).unwrap();
        assert!(!conf.contains("nas-pass"));
    });
    // D-208: the NAS's Cleis data erased (the vault, its piece), the place disconnected.
    act(cx, h, |w, cx| w.click("place-more-main", cx));
    act(cx, h, |w, cx| w.click("place-erase-main", cx));
    act(cx, h, |w, cx| w.click("confirm-ok", cx));
    until(cx, "nothing of Cleis on the NAS", |_| {
        !files
            .lock()
            .unwrap()
            .keys()
            .any(|k| k.starts_with("/home/Cleis/demo."))
    });
    until(cx, "disconnected", |cx| {
        app.read_with(
            cx,
            |a, _| matches!(&a.phase, Phase::Main(s) if s.sync.remote.is_none() && !s.sync.busy),
        )
    });
    assert!(path.exists());
}

/// 01/12/2026 ("the connection must work even without a master password"): the place holds a
/// vault without a password. With the key kept beside it in the account (D-96) nothing is
/// typed: merged, then open here with nothing. Without that key, its recovery key is asked.
#[gpui_kit::test]
fn another_vault_without_a_password(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let make_online = |name: &str| {
        let online_dir = dir.path().join(name);
        std::fs::create_dir_all(&online_dir).unwrap();
        let file = online_dir.join("vault.cleis");
        cleis_app::demo::create(&file).unwrap();
        let mut v = cleis_store::LockedVault::open(&file)
            .unwrap()
            .unlock(cleis_app::demo::PASSWORD)
            .unwrap();
        let recovery = v.new_recovery_key().unwrap().to_string();
        let key = cleis_app::remote::AccountKey::make(&v).unwrap();
        let items = v.entries().unwrap().len();
        v.remove_password().unwrap();
        (online_dir, recovery, key, items)
    };
    let mine = |name: &str| {
        let path = dir.path().join(name).join("vault.cleis");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let v = cleis_store::Vault::create(
            &path,
            cleis_app::demo::PASSWORD,
            seamline_crypto::KdfParams::insecure_for_tests(),
        )
        .unwrap();
        v.put_entry(&cleis_core::Entry::new(v.home_space(), "Made here"))
            .unwrap();
        path
    };

    // 1. The account key found: Merge, Continue, nothing typed.
    let (online_dir, _, key, items) = make_online("online-a");
    let path = mine("a");
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    unlock(cx, h);
    cx.run_until_parked();
    app.update(cx, |a, cx| {
        a.set_sync_folder(&online_dir, cleis_app::sync::Provider::Folder, cx)
    });
    cx.run_until_parked();
    assert!(window_has(cx, h, "other-vault"));
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let ask = s.other_vault.as_mut().unwrap();
        assert!(!ask.has_password);
        // As read from the account beside the vault (a folder place has none: given here).
        ask.account_key = Some(key);
        cx.notify();
    });
    cx.run_until_parked();
    assert!(!window_has(cx, h, "ov-password"), "nothing to type");
    act(cx, h, |w, cx| w.click("ov-go", cx));
    until(cx, "merged and open with nothing", |cx| {
        app.read_with(
            cx,
            |a, _| matches!(&a.phase, Phase::Main(s) if s.entries.len() == items + 1),
        )
    });
    assert_eq!(
        cleis_app::opening::mode(&path),
        cleis_app::opening::Mode::Nothing
    );

    // 2. No account key: the recovery key is asked; a wrong one is said.
    let (online_dir, recovery, _, items) = make_online("online-b");
    let path = mine("b");
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    unlock(cx, h);
    cx.run_until_parked();
    app.update(cx, |a, cx| {
        a.set_sync_folder(&online_dir, cleis_app::sync::Provider::Folder, cx)
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("ov-go", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.other_vault.as_ref().unwrap().error.is_some(), "asked");
    });
    act(cx, h, |w, cx| {
        w.click("ov-password", cx);
        w.input("AAAA-BBBB-CCCC", cx);
        w.click("ov-go", cx);
    });
    until(cx, "a wrong key is said", |cx| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s
                .other_vault
                .as_ref()
                .is_some_and(|o| !o.busy && o.error.is_some()),
            _ => false,
        })
    });
    act(cx, h, |w, cx| {
        w.click("ov-password", cx);
        w.press("ctrl-a", cx);
        w.input(&recovery, cx);
        w.click("ov-go", cx);
    });
    until(cx, "merged and open", |cx| {
        app.read_with(
            cx,
            |a, _| matches!(&a.phase, Phase::Main(s) if s.entries.len() == items + 1),
        )
    });
}

/// Mockup 84f: an account's contacts Read into My contacts, then Read and write: a contact
/// made in Cleis reaches the account; "All" brings its other folder into a personal folder of
/// the same name. The organization's contacts are never touched.
#[gpui_kit::test]
fn account_contacts_read_and_written(cx: &mut TestAppContext) {
    let (base, st) = fake_cloud();
    *st.calendars.lock().unwrap() = vec![("cal-a".into(), "Calendar".into(), true)];
    // A folder of its own: the fake serves the account's contacts as they change.
    st.ofolders
        .lock()
        .unwrap()
        .push(("f1".into(), "Suppliers".into()));
    st.ocontacts.lock().unwrap().push((
        String::new(),
        serde_json::json!({
            "id": "r1", "changeKey": "k1", "displayName": "Nora Fictive",
            "givenName": "Nora", "surname": "Fictive",
            "emailAddresses": [{"address": "nora@example-client.com"}],
            "lastModifiedDateTime": "2026-12-09T10:00:00Z",
        }),
    ));
    st.ocontacts.lock().unwrap().push((
        "f1".into(),
        serde_json::json!({
            "id": "r2", "changeKey": "k1", "displayName": "Paul Example",
            "givenName": "Paul", "surname": "Example",
            "lastModifiedDateTime": "2026-12-09T10:00:00Z",
        }),
    ));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    app.update(cx, |a, _| {
        a.cloud_hosts = cleis_app::cloud::CloudHosts::stand_in(&base)
    });
    cx.run_until_parked();
    unlock(cx, h);
    act(cx, h, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.settings_page = "Accounts";
        }
        cx.notify();
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("set-outlook-add", cx));
    // 17/12/2026: the sign-in dialog first, the browser on Continue.
    act(cx, h, |w, cx| w.click("set-connect-microsoft", cx));
    assert!(
        window_has(cx, h, "cloud-vault"),
        "Sync my Private Data offered, unticked"
    );
    click_now(cx, h, "cloud-continue");
    outlook_browser(cx, &app);
    let has = |cx: &mut TestAppContext, name: &str| {
        let name = name.to_owned();
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s
                .contacts
                .iter()
                .find(|c| c.display_name() == name)
                .map(|c| c.space),
            _ => None,
        })
    };
    until(cx, "the calendar read", |cx| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => !s.prefs.calendar.outside.is_empty(),
            _ => false,
        })
    });
    if window_has(cx, h, "use-for") {
        act(cx, h, |w, cx| w.click("use-for-done", cx));
    }
    let card = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        cleis_app::screens::accounts::cards(s)
            .iter()
            .position(|c| c.address == "lea@example-studio.com")
            .unwrap()
    });
    let before = has(cx, "Nora Fictive");
    // Read: its contacts into My contacts.
    let ro = format!("acc-ct-ro-{card}");
    reveal(cx, h, &ro);
    act(cx, h, |w, cx| w.click(ro.clone(), cx));
    until(cx, "its contact read", |cx| {
        has(cx, "Nora Fictive").is_some()
    });
    let mine = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => cleis_app::screens::contacts::personal_default(s),
        _ => None,
    });
    assert!(before.is_none());
    assert_eq!(has(cx, "Nora Fictive"), mine, "into My contacts");
    assert!(
        has(cx, "Paul Example").is_none(),
        "its own folder only (16/12/2026: no Its folders)"
    );
    // Read and write: a contact made in Cleis reaches the account.
    let rw = format!("acc-ct-rw-{card}");
    reveal(cx, h, &rw);
    act(cx, h, |w, cx| w.click(rw.clone(), cx));
    cx.run_until_parked();
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let mut c = cleis_core::Contact::new(mine.unwrap());
        c.given = "Iris".into();
        c.family = "Sample".into();
        s.vault.put_contact(&c).unwrap();
        let _ = cleis_app::sync::reload(s);
        a.account_contacts_sync(
            &cleis_app::account_contacts::id_of(
                cleis_core::outside::Provider::Microsoft,
                "lea@example-studio.com",
            ),
            cx,
        );
    });
    until(cx, "the Cleis contact written", |_| {
        st.ocontacts
            .lock()
            .unwrap()
            .iter()
            .any(|(f, v)| f.is_empty() && v["givenName"] == "Iris")
    });
    // D-306: links lost (the record put back by a server, a sync cut short), synced twice
    // more: the same people are linked again, nothing doubles on either side.
    let id = cleis_app::account_contacts::id_of(
        cleis_core::outside::Provider::Microsoft,
        "lea@example-studio.com",
    );
    for _ in 0..2 {
        app.update(cx, |a, cx| {
            let Phase::Main(s) = &mut a.phase else {
                panic!()
            };
            let mut m = cleis_app::account_contacts::all(s)
                .into_iter()
                .find(|m| m.id == id)
                .unwrap();
            for f in &mut m.folders {
                f.links.clear();
            }
            m.last_at = 0;
            s.vault.put_mailbox(&m).unwrap();
            a.account_contacts_sync(&id, cx);
        });
        until(cx, "synced again", |cx| {
            app.read_with(cx, |a, _| match &a.phase {
                Phase::Main(s) => !s.mailbox.accounts_busy.contains(&id),
                _ => false,
            })
        });
    }
    let remote = |given: &str| {
        st.ocontacts
            .lock()
            .unwrap()
            .iter()
            .filter(|(f, v)| f.is_empty() && v["givenName"] == given)
            .count()
    };
    assert_eq!(remote("Iris"), 1, "not written twice to the account");
    assert_eq!(remote("Nora"), 1);
    let here = |given: &str| {
        let given = given.to_owned();
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.contacts.iter().filter(|c| c.given == given).count(),
            _ => 0,
        })
    };
    assert_eq!(here("Iris"), 1, "not brought back twice");
    assert_eq!(here("Nora"), 1);
    // Off: nothing more is read.
    let off = format!("acc-ct-off-{card}");
    reveal(cx, h, &off);
    act(cx, h, |w, cx| w.click(off.clone(), cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(
            cleis_app::account_contacts::mode(
                s,
                cleis_core::outside::Provider::Microsoft,
                "lea@example-studio.com"
            ),
            cleis_app::screens::accounts::Mode::Off
        );
    });
}

/// Scenario (22/12/2026, D-313): an event of My calendar repeated every week goes to the account
/// as one series, on this computer's hours; its occurrences are never read back as events. Its
/// title changed: the series follows, an occurrence changed in the account stays. Its link lost:
/// found again, never made twice. No longer repeated: one event. While another computer runs an
/// older Cleis: one event too. An event made for the account's own calendar and repeated: its
/// occurrences are read in its place, with its page.
fn series_in(cx: &mut TestAppContext, google: bool) {
    use cleis_core::work::{Event, Repeat};
    let (base, st) = fake_cloud();
    let cal = if google {
        "lea@example-mail.com"
    } else {
        "cal-a"
    };
    if google {
        *st.email.lock().unwrap() = cal.into();
    }
    *st.calendars.lock().unwrap() = vec![(cal.into(), "Calendar".into(), true)];
    let today = cleis_app::screens::agenda::today();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    app.update(cx, |a, _| {
        a.cloud_hosts = cleis_app::cloud::CloudHosts::stand_in(&base)
    });
    cx.run_until_parked();
    unlock(cx, h);
    fn with<R>(
        cx: &mut TestAppContext,
        app: &Entity<CleisApp>,
        f: impl FnOnce(&mut cleis_app::app::Session) -> R,
    ) -> R {
        app.update(cx, |a, _| match &mut a.phase {
            Phase::Main(s) => f(s),
            _ => panic!(),
        })
    }
    let id = cleis_core::EventId::new();
    let old = cleis_core::device::Device {
        id: "other".into(),
        name: "STUDIO-PC".into(),
        os: "Windows".into(),
        version: "0.5.7".into(),
        first_seen: 1,
        last_seen: cleis_core::now(),
        forgotten: false,
    };
    with(cx, &app, |s| {
        for d in s.vault.devices().unwrap() {
            s.vault
                .put_device(&cleis_core::device::Device {
                    version: "0.5.8".into(),
                    ..d
                })
                .unwrap();
        }
        assert!(cleis_app::outlook::series_on(s));
        s.vault.put_device(&old).unwrap();
        assert!(!cleis_app::outlook::series_on(s));
        for e in s.agenda.events.drain(..) {
            s.vault.purge_event(e.id).unwrap();
        }
        for k in s.agenda.tasks.drain(..) {
            s.vault.purge_task(k.id).unwrap();
        }
        let e = Event {
            id,
            space: s.vault.home_space(),
            title: "Stand-up".into(),
            day: today + 1,
            end_day: today + 1,
            start: Some(570),
            end: Some(600),
            repeat: Repeat::Weekly,
            ..Default::default()
        };
        s.vault.put_event(&e).unwrap();
        s.agenda.events.push(e);
    });
    act(cx, h, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.settings_page = "Accounts";
        }
        cx.notify();
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("set-outlook-add", cx));
    let which = if google {
        "set-connect-google"
    } else {
        "set-connect-microsoft"
    };
    act(cx, h, |w, cx| w.click(which, cx));
    click_now(cx, h, "cloud-continue");
    account_browser(
        cx,
        &app,
        if google {
            "auth/calendar.events"
        } else {
            "Calendars.ReadWrite"
        },
    );
    let there = || {
        st.events
            .lock()
            .unwrap()
            .get(cal)
            .cloned()
            .unwrap_or_default()
    };
    let name = if google { "summary" } else { "subject" };
    until(cx, "one event written", |_| there().len() == 1);
    until(cx, "its copy noted", |cx| {
        with(cx, &app, |s| s.agenda.events[0].copy.is_some())
    });
    assert!(
        there()[0].get("recurrence").is_none(),
        "an older Cleis runs"
    );
    let read = |cx: &mut TestAppContext| {
        app.update(cx, cleis_app::outlook::read_accounts);
        until(cx, "read", |cx| {
            with(cx, &app, |s| s.agenda.outside_busy.is_empty())
        });
    };
    let titles = |cx: &mut TestAppContext| {
        with(cx, &app, |s| {
            let mut t: Vec<String> = s.agenda.events.iter().map(|e| e.title.clone()).collect();
            t.sort();
            t
        })
    };

    // The other computer brought up to date: the copy becomes a series, the same one.
    let first = there()[0]["id"].clone();
    with(cx, &app, |s| {
        s.vault
            .put_device(&cleis_core::device::Device {
                version: "0.5.8".into(),
                ..old.clone()
            })
            .unwrap();
    });
    read(cx);
    let one = there();
    assert_eq!(one.len(), 1);
    assert_eq!(one[0]["id"], first);
    assert!(!one[0]["start"]["timeZone"].is_null());
    let start = format!("{}T09:30:00", cleis_core::work::iso(today + 1));
    assert_eq!(one[0]["start"]["dateTime"], start.as_str());
    if google {
        let rule = one[0]["recurrence"][0].as_str().unwrap();
        assert!(rule.starts_with("RRULE:FREQ=WEEKLY;BYDAY="), "{rule}");
    } else {
        assert_eq!(one[0]["recurrence"]["pattern"]["type"], "weekly");
        assert_eq!(one[0]["recurrence"]["range"]["type"], "noEnd");
    }
    read(cx);
    assert_eq!(titles(cx), ["Stand-up"], "no occurrence read back");

    // An occurrence renamed in the account; then the series' title in Cleis.
    st.events.lock().unwrap().get_mut(cal).unwrap()[0]["renamed"] = "Stand-up, long".into();
    st.patches.lock().unwrap().clear();
    with(cx, &app, |s| {
        s.agenda.events[0].title = "Morning stand-up".into();
        s.vault.put_event(&s.agenda.events[0].clone()).unwrap();
    });
    read(cx);
    assert_eq!(there()[0][name], "Morning stand-up");
    assert_eq!(there()[0]["renamed"], "Stand-up, long", "it stays");
    let sent = st.patches.lock().unwrap().clone();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].get("start").is_none() && sent[0].get("recurrence").is_none());
    read(cx);
    assert_eq!(st.patches.lock().unwrap().len(), 1, "sent once");
    assert_eq!(titles(cx), ["Morning stand-up"]);

    // The hour changed: the times go with the rule.
    with(cx, &app, |s| {
        s.agenda.events[0].start = Some(600);
        s.agenda.events[0].end = Some(630);
        s.vault.put_event(&s.agenda.events[0].clone()).unwrap();
    });
    read(cx);
    let last = st.patches.lock().unwrap().last().cloned().unwrap();
    assert!(!last["recurrence"].is_null() && !last["start"].is_null());

    // The link lost (an answer that never came): found again.
    with(cx, &app, |s| {
        s.agenda.events[0].copy = None;
        s.vault.put_event(&s.agenda.events[0].clone()).unwrap();
    });
    read(cx);
    assert_eq!(there().len(), 1, "never made twice");
    assert_eq!(titles(cx), ["Morning stand-up"]);

    // No longer repeated.
    with(cx, &app, |s| {
        s.agenda.events[0].repeat = Repeat::Never;
        s.vault.put_event(&s.agenda.events[0].clone()).unwrap();
    });
    read(cx);
    let one = there();
    assert_eq!(one.len(), 1);
    let rule = &one[0]["recurrence"];
    assert!(
        rule.is_null() || rule.as_array().unwrap().is_empty(),
        "{rule}"
    );
    // Erased here: taken away there.
    with(cx, &app, |s| {
        let e = s.agenda.events.remove(0);
        cleis_app::outlook::event_copy_gone(s, &e);
        s.vault.purge_event(e.id).unwrap();
    });
    read(cx);
    assert!(there().is_empty());

    // An event of the account's own calendar, repeated.
    let page = cleis_core::PageId::new();
    with(cx, &app, |s| {
        let key = s.prefs.calendar.outside[..]
            .iter()
            .find(|c| c.is_account() && c.writable() && c.key.ends_with(cal))
            .unwrap()
            .key
            .clone();
        let e = Event {
            id: cleis_core::EventId::new(),
            space: s.vault.home_space(),
            title: "Rehearsal".into(),
            day: today + 2,
            end_day: today + 2,
            repeat: Repeat::Daily,
            page: Some(page),
            outside: Some(cleis_core::outside::OutsideRef {
                calendar: key,
                ..Default::default()
            }),
            ..Default::default()
        };
        s.vault.put_event(&e).unwrap();
        s.agenda.events.push(e);
    });
    for _ in 0..2 {
        read(cx);
        assert_eq!(there().len(), 1);
        with(cx, &app, |s| {
            let mut days: Vec<i64> = s.agenda.events.iter().map(|e| e.day).collect();
            days.sort();
            assert_eq!(days, [today + 2, today + 3, today + 4]);
            assert!(s.agenda.events.iter().all(|e| {
                e.title == "Rehearsal"
                    && e.repeat == Repeat::Never
                    && e.page == Some(page)
                    && e.outside.is_some()
            }));
        });
    }
}

#[gpui_kit::test]
fn repeated_events_are_series_in_outlook(cx: &mut TestAppContext) {
    series_in(cx, false);
}

#[gpui_kit::test]
fn repeated_events_are_series_in_google(cx: &mut TestAppContext) {
    series_in(cx, true);
}
