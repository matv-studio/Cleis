//! Bitwarden's JSON export (D-152; format of `bitwarden.com/help/condition-bitwarden-import`):
//! `{ "encrypted": false, "folders": [{id, name}], "items": [...] }`, or an organization's with
//! `collections` and `collectionIds`. Each item becomes a row of the table the CSV import already
//! reads (same columns as Bitwarden's CSV: folder, name, login_uri, login_username,
//! login_password, login_totp, notes), so the steps after (columns, review, folders) are the same.
//! Logins, secure notes, cards, identities and SSH keys; custom fields become columns of their
//! name (kept in Notes unless one picks a column).

use crate::import_csv::{ImportError, Preview, preview_of};
use serde_json::Value;

const BASE: [&str; 7] = [
    "folder",
    "name",
    "login_uri",
    "login_username",
    "login_password",
    "login_totp",
    "notes",
];

/// Whether the bytes look like a JSON export rather than a CSV.
pub fn looks_like_json(text: &str) -> bool {
    text.trim_start_matches('\u{feff}')
        .trim_start()
        .starts_with('{')
}

fn s(v: &Value, k: &str) -> String {
    match v.get(k) {
        Some(Value::String(x)) => x.trim().to_owned(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

/// Reads a Bitwarden export into the import's table.
pub fn bitwarden_preview(text: &str) -> Result<Preview, ImportError> {
    let root: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| ImportError::Json(e.to_string()))?;
    if root.get("encrypted").and_then(Value::as_bool) == Some(true) {
        return Err(ImportError::Encrypted);
    }
    let items = root
        .get("items")
        .and_then(Value::as_array)
        .ok_or(ImportError::Empty)?;
    let names = |key: &str| -> Vec<(String, String)> {
        root.get(key)
            .and_then(Value::as_array)
            .map(|a| a.iter().map(|f| (s(f, "id"), s(f, "name"))).collect())
            .unwrap_or_default()
    };
    let folders = names("folders");
    let collections = names("collections");
    let mut headers: Vec<String> = BASE.iter().map(|h| (*h).to_owned()).collect();
    let mut rows: Vec<Vec<String>> = vec![];
    let col = |headers: &mut Vec<String>, h: &str| -> usize {
        match headers.iter().position(|x| x == h) {
            Some(i) => i,
            None => {
                headers.push(h.to_owned());
                headers.len() - 1
            }
        }
    };
    for it in items {
        let mut row = vec![String::new(); headers.len()];
        let set = |headers: &mut Vec<String>, row: &mut Vec<String>, h: &str, v: String| {
            if v.is_empty() {
                return;
            }
            let i = col(headers, h);
            if row.len() <= i {
                row.resize(i + 1, String::new());
            }
            if row[i].is_empty() {
                row[i] = v;
            } else {
                row[i] = format!("{}\n{v}", row[i]);
            }
        };
        let folder = {
            let fid = s(it, "folderId");
            folders
                .iter()
                .find(|(id, _)| !fid.is_empty() && *id == fid)
                .map(|(_, n)| n.clone())
                .or_else(|| {
                    let ids = it.get("collectionIds")?.as_array()?;
                    let first = ids.first()?.as_str()?;
                    collections
                        .iter()
                        .find(|(id, _)| id == first)
                        .map(|(_, n)| n.clone())
                })
                .unwrap_or_default()
        };
        set(&mut headers, &mut row, "folder", folder);
        set(&mut headers, &mut row, "name", s(it, "name"));
        set(&mut headers, &mut row, "notes", s(it, "notes"));
        if let Some(l) = it.get("login") {
            let uris: Vec<String> = l
                .get("uris")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|u| s(u, "uri"))
                        .filter(|u| !u.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            set(&mut headers, &mut row, "login_uri", uris.join("\n"));
            set(&mut headers, &mut row, "login_username", s(l, "username"));
            set(&mut headers, &mut row, "login_password", s(l, "password"));
            set(&mut headers, &mut row, "login_totp", s(l, "totp"));
        }
        if let Some(c) = it.get("card").filter(|c| c.is_object()) {
            for (k, h) in [
                ("cardholderName", "Cardholder"),
                ("brand", "Card brand"),
                ("number", "Card number"),
                ("expMonth", "Expiry month"),
                ("expYear", "Expiry year"),
                ("code", "Security code"),
            ] {
                set(&mut headers, &mut row, h, s(c, k));
            }
        }
        if let Some(c) = it.get("identity").filter(|c| c.is_object()) {
            let full = ["title", "firstName", "middleName", "lastName"]
                .iter()
                .map(|k| s(c, k))
                .filter(|x| !x.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            set(&mut headers, &mut row, "Full name", full);
            for (k, h) in [
                ("company", "Company"),
                ("email", "Email"),
                ("phone", "Phone"),
                ("ssn", "Social security number"),
                ("passportNumber", "Passport number"),
                ("licenseNumber", "Licence number"),
            ] {
                set(&mut headers, &mut row, h, s(c, k));
            }
            if s(c, "username").is_empty() {
                set(&mut headers, &mut row, "login_username", s(c, "email"));
            } else {
                set(&mut headers, &mut row, "login_username", s(c, "username"));
            }
            let addr = [
                "address1",
                "address2",
                "address3",
                "postalCode",
                "city",
                "state",
                "country",
            ]
            .iter()
            .map(|k| s(c, k))
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
            set(&mut headers, &mut row, "Address", addr);
        }
        if let Some(c) = it.get("sshKey").filter(|c| c.is_object()) {
            set(&mut headers, &mut row, "SSH public key", s(c, "publicKey"));
            set(
                &mut headers,
                &mut row,
                "SSH private key",
                s(c, "privateKey"),
            );
            set(
                &mut headers,
                &mut row,
                "SSH fingerprint",
                s(c, "keyFingerprint"),
            );
        }
        if let Some(fs) = it.get("fields").and_then(Value::as_array) {
            for f in fs {
                let name = s(f, "name");
                let name = if name.is_empty() {
                    "Field".to_owned()
                } else {
                    name
                };
                set(&mut headers, &mut row, &name, s(f, "value"));
            }
        }
        if row.iter().any(|c| !c.is_empty()) {
            rows.push(row);
        }
    }
    if rows.is_empty() {
        return Err(ImportError::Empty);
    }
    let n = headers.len();
    for r in &mut rows {
        r.resize(n, String::new());
    }
    Ok(preview_of(headers, rows, b','))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import_csv::{Target, build};

    const SAMPLE: &str = r#"{
      "encrypted": false,
      "folders": [{ "id": "f1", "name": "Social" }],
      "items": [
        { "id": "1", "folderId": "f1", "type": 1, "name": "Example Social", "notes": "Old account",
          "favorite": true,
          "fields": [{ "name": "Recovery email", "value": "backup@example-studio.com", "type": 0 }],
          "login": { "uris": [{ "match": null, "uri": "https://example-social.com" },
                              { "match": null, "uri": "https://app.example-social.com" }],
                     "username": "lea@example-studio.com", "password": "Demo-pass-1!",
                     "totp": "JBSWY3DPEHPK3PXP" } },
        { "id": "2", "folderId": null, "type": 2, "name": "Wi-Fi", "notes": "Guest: example-guest",
          "secureNote": { "type": 0 } },
        { "id": "3", "folderId": null, "type": 3, "name": "Company card",
          "card": { "cardholderName": "Lea Martin", "brand": "Visa", "number": "4111 1111 1111 1111",
                    "expMonth": "12", "expYear": "2028", "code": "123" } }
      ]
    }"#;

    #[test]
    fn reads_a_bitwarden_export() {
        assert!(looks_like_json(SAMPLE));
        let p = bitwarden_preview(SAMPLE).unwrap();
        assert_eq!(p.rows.len(), 3);
        let target = |h: &str| {
            p.mappings
                .iter()
                .find(|m| m.header == h)
                .map(|m| m.target.clone())
                .unwrap()
        };
        assert_eq!(target("login_uri"), Target::Website);
        assert_eq!(target("login_password"), Target::Password);
        assert_eq!(target("login_totp"), Target::Totp);
        assert_eq!(target("folder"), Target::Folder);
        let space = crate::SpaceId::new();
        let o = build(&p, &p.mappings, space, "EUR", &[]);
        let e = &o.entries[0];
        assert_eq!(e.name, "Example Social");
        assert_eq!(e.username, "lea@example-studio.com");
        assert_eq!(e.urls.len(), 2, "both addresses");
        assert!(e.totp.is_some());
        assert!(
            e.notes
                .contains("Recovery email: backup@example-studio.com")
        );
        assert_eq!(o.folders[0].as_deref(), Some("Social"));
        assert!(
            o.entries[2]
                .notes
                .contains("Card number: 4111 1111 1111 1111")
        );
    }

    #[test]
    fn refuses_an_encrypted_one() {
        assert!(matches!(
            bitwarden_preview(r#"{"encrypted": true, "data": "x"}"#),
            Err(ImportError::Encrypted)
        ));
    }
}
