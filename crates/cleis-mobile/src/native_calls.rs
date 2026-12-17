//! What the Java screens without the app ask (D-295, `FillActivity`): the vault opened for a
//! moment (the fingerprint's key or the password), an answer, the vault closed again.
//!   `{"op":"fill","vault":…,"key"|"password":…,"sealed":…,"domain":…,"package":…}` →
//!   `{"items":[{"name","user","password"}]}`: the logins for the web page or the app, best
//!   first (`cleis_core::autofill::rank`, as on the computer).
//!   `{"op":"code","vault":…,"id":…}` → `{"name","code"}`: the 2FA code of the widget's row.
//! A failure: `{"error":…}` (`"why":"wrong"` for a wrong password).

use cleis_core::autofill::{Context, rank};
use cleis_store::{LockedVault, StoreError, Vault};
use serde_json::{Value, json};

/// The logins offered at most.
const ITEMS: usize = 8;

fn open(req: &Value) -> Result<Vault, Value> {
    let path = std::path::PathBuf::from(req["vault"].as_str().unwrap_or_default());
    let locked = LockedVault::open(&path).map_err(|e| json!({"error": e.to_string()}))?;
    if let (Some(key), Some(sealed)) = (req["key"].as_str(), req["sealed"].as_str()) {
        let key = crate::native::unb64(key)
            .and_then(|k| <[u8; 32]>::try_from(k.as_slice()).ok())
            .ok_or_else(|| json!({"error": "unreadable key"}))?;
        let sealed =
            crate::native::unb64(sealed).ok_or_else(|| json!({"error": "unreadable key"}))?;
        let key = zeroize::Zeroizing::new(key);
        return locked
            .unlock_device(&key, &sealed)
            .map_err(|e| json!({"error": e.to_string()}));
    }
    let pw = req["password"].as_str().unwrap_or_default();
    locked.unlock(pw).map_err(|e| match e {
        StoreError::WrongPassword => json!({"error": "Wrong password", "why": "wrong"}),
        e => json!({"error": e.to_string()}),
    })
}

/// Where the fields are: the page's address, or the app (its package's words as a title).
fn context_of(req: &Value) -> Context {
    let domain = req["domain"].as_str().unwrap_or_default();
    let package = req["package"].as_str().unwrap_or_default();
    Context {
        program: package.to_owned(),
        app_name: String::new(),
        title: package.replace(['.', '_'], " "),
        url: (!domain.is_empty()).then(|| format!("https://{domain}")),
    }
}

pub fn answer(request: &str) -> String {
    let Ok(req) = serde_json::from_str::<Value>(request) else {
        return json!({"error": "bad request"}).to_string();
    };
    let v = match open(&req) {
        Ok(v) => v,
        Err(e) => return e.to_string(),
    };
    let entries = v.entries().unwrap_or_default();
    let out = match req["op"].as_str() {
        Some("fill") => {
            let ctx = context_of(&req);
            let items: Vec<Value> = rank(&entries, &ctx)
                .into_iter()
                .filter_map(|c| entries.iter().find(|e| e.id == c.entry))
                .filter(|e| !e.password.is_empty() || !e.username.is_empty())
                .take(ITEMS)
                .map(|e| json!({"name": e.name, "user": e.username, "password": e.password}))
                .collect();
            json!({ "items": items })
        }
        Some("code") => {
            let id = req["id"].as_str().unwrap_or_default();
            match entries
                .iter()
                .find(|e| e.id.to_string() == id)
                .and_then(|e| e.totp.as_ref().map(|t| (e, t)))
            {
                Some((e, t)) => {
                    let code = t.code_at(cleis_core::now());
                    json!({"name": e.name, "code": code})
                }
                None => json!({"error": "This code is no longer in Cleis"}),
            }
        }
        _ => json!({"error": "unknown request"}),
    };
    out.to_string()
}

/// The function `cleis_android::android::bridge` calls (`Native.call` of the Java).
#[cfg(target_os = "android")]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
fn cleis_native_call(request: &str) -> String {
    answer(request)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logins_for_a_page_and_a_code_for_the_widget() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.cleis");
        crate::demo::create(&path).unwrap();
        let vault = path.to_string_lossy().into_owned();
        let fill = |domain: &str, package: &str, pw: &str| -> Value {
            serde_json::from_str(&answer(
                &json!({"op":"fill","vault":vault,"password":pw,"domain":domain,"package":package})
                    .to_string(),
            ))
            .unwrap()
        };
        // A web page: the item of its site.
        let a = fill(
            "github.example-saas.com",
            "com.android.chrome",
            crate::demo::PASSWORD,
        );
        assert_eq!(a["items"][0]["name"], "GitHub");
        assert_eq!(a["items"][0]["user"], "lea@example-studio.com");
        assert!(
            a["items"][0]["password"]
                .as_str()
                .unwrap()
                .starts_with("Demo-")
        );
        // An app: its package's words find the item by its name.
        let a = fill("", "com.example.figma", crate::demo::PASSWORD);
        assert_eq!(a["items"][0]["name"], "Figma");
        // A wrong password says so.
        let a = fill("github.example-saas.com", "", "nope");
        assert_eq!(a["why"], "wrong");
        // The widget's code: six digits for a 2FA item.
        let v = LockedVault::open(&path)
            .unwrap()
            .unlock(crate::demo::PASSWORD)
            .unwrap();
        let id = v
            .entries()
            .unwrap()
            .into_iter()
            .find(|e| e.name == "GitHub")
            .unwrap()
            .id
            .to_string();
        drop(v);
        let c: Value = serde_json::from_str(&answer(
            &json!({"op":"code","vault":vault,"password":crate::demo::PASSWORD,"id":id})
                .to_string(),
        ))
        .unwrap();
        assert_eq!(c["name"], "GitHub");
        assert_eq!(c["code"].as_str().unwrap().len(), 6);
    }
}
