//! The phone's language (mockup 78d, More › Language): English in the code, French from the
//! computer's `cleis-app/i18n/fr.json` (shared, as the icons are) and the phone's own
//! `cleis-mobile/i18n/fr.json` for the words only the phone shows. `tr` gives a text in the
//! language chosen; `trf!` fills `{}` in a translated template. A text missing from both files
//! stays in English. Chosen on this phone only (`PhoneSettings::lang`).

use std::cell::Cell;
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::LazyLock;

thread_local! {
    /// Per thread: the interface draws on one thread, and each test runs its own app on its own.
    static FRENCH: Cell<bool> = const { Cell::new(false) };
}

static FR: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let mut map: HashMap<String, String> =
        serde_json::from_str(include_str!("../../cleis-app/i18n/fr.json")).unwrap_or_default();
    let phone: HashMap<String, String> =
        serde_json::from_str(include_str!("../i18n/fr.json")).unwrap_or_default();
    map.extend(phone);
    map.into_iter()
        .map(|(k, v)| -> (&'static str, &'static str) { (k.leak(), v.leak()) })
        .collect()
});

/// Languages offered: `(tag, name in that language)`.
pub const LANGUAGES: [(&str, &str); 2] = [("en", "English"), ("fr", "Français")];

/// Sets the language from a tag (`en`, `fr`, `fr-FR`); anything else is English.
pub fn set_language(tag: &str) {
    let fr = tag
        .split(['-', '_'])
        .next()
        .is_some_and(|p| p.eq_ignore_ascii_case("fr"));
    FRENCH.with(|f| f.set(fr));
}

pub fn is_french() -> bool {
    FRENCH.with(Cell::get)
}

/// The text in the chosen language.
/// English shown otherwise than its key (the computer's: Library is shown as Stack).
static EN_SHOWN: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let map: HashMap<String, String> =
        serde_json::from_str(include_str!("../../cleis-app/i18n/en.json")).unwrap_or_default();
    map.into_iter()
        .map(|(k, v)| -> (&'static str, &'static str) { (k.leak(), v.leak()) })
        .collect()
});

pub fn tr(s: &'static str) -> &'static str {
    let plain = s.split("@@").next().unwrap_or(s);
    if is_french() {
        FR.get(s).copied().unwrap_or(plain)
    } else {
        EN_SHOWN.get(s).copied().unwrap_or(plain)
    }
}

/// A text known only at run time (a name from a list): translated when a file has it.
pub fn tr_owned(s: &str) -> String {
    if is_french() {
        FR.get(s).map_or_else(|| s.to_owned(), |t| (*t).to_owned())
    } else {
        EN_SHOWN
            .get(s)
            .map_or_else(|| s.to_owned(), |t| (*t).to_owned())
    }
}

/// Fills `{}` in order, or `{0}`, `{1}`… by position.
pub fn fill(template: &str, args: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut next = 0;
    let mut rest = template;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find('}') {
            Some(j) if after[..j].chars().all(|c| c.is_ascii_digit()) => {
                let at = if j == 0 {
                    next += 1;
                    next - 1
                } else {
                    after[..j].parse().unwrap_or(usize::MAX)
                };
                if let Some(a) = args.get(at) {
                    out.push_str(&a.to_string());
                }
                rest = &after[j + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// `trf!("{} of {} items", n, total)`: the template translated, then filled.
#[macro_export]
macro_rules! trf {
    ($t:literal $(, $a:expr)* $(,)?) => {
        $crate::i18n::fill($crate::i18n::tr($t), &[$(&$a as &dyn std::fmt::Display),*])
    };
}

/// A month's name for a title (`December`, `Décembre`); `m` from 1.
pub fn month(m: u32) -> String {
    tr_owned(cleis_core::work::MONTHS[m as usize - 1])
}

/// A month's name inside a phrase (`December`, `décembre`).
pub fn month_in(m: u32) -> String {
    let name = month(m);
    if is_french() {
        name.to_lowercase()
    } else {
        name
    }
}

/// A month's short name (`Dec`, `déc.`).
pub fn month_abbr(m: u32) -> String {
    tr_owned(&cleis_core::work::MONTHS[m as usize - 1][..3])
}

/// A weekday's short name (`Mon`, `lun.`); 0 is Monday.
pub fn weekday(w: u32) -> String {
    tr_owned(cleis_core::work::WEEKDAYS[w as usize])
}

/// A weekday's name (`Monday`, `lundi`).
pub fn weekday_long(w: u32) -> String {
    tr_owned(cleis_core::work::WEEKDAYS_LONG[w as usize])
}

/// A weekday's letter (`M`, `L`).
pub fn weekday_letter(w: u32) -> String {
    weekday(w)
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default()
}

/// `n item(s)` with the noun in the language chosen (`{} items` / `{} éléments`).
pub fn plural(n: usize, one: &str, many: &str) -> String {
    let word = tr_owned(if n == 1 { one } else { many });
    format!("{n} {word}")
}

/// A space's name: the person's own spaces (`My vault`, `My contacts`) translated, the
/// others as their owner named them.
pub fn space(name: &str) -> String {
    if name == "My vault" || name == "My contacts" {
        tr_owned(name)
    } else {
        name.to_owned()
    }
}

/// Every phone text marked for translation that neither file has (the tests list them).
pub fn missing(texts: &[&str]) -> Vec<String> {
    texts
        .iter()
        .filter(|t| !FR.contains_key(**t))
        .map(|t| (*t).to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every text the phone marks with `tr("…")` or `trf!("…")` has its French.
    #[test]
    fn every_marked_text_is_translated() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
        let mut texts = Vec::new();
        for f in std::fs::read_dir(dir).unwrap().flatten() {
            let body = std::fs::read_to_string(f.path()).unwrap();
            for start in ["tr(\"", "trf!(\""] {
                for (i, _) in body.match_indices(start) {
                    let rest = &body[i + start.len()..];
                    if let Some(end) = rest.find('"') {
                        texts.push(rest[..end].to_owned());
                    }
                }
            }
        }
        texts.retain(|t| t.chars().any(char::is_alphabetic) && !t.contains('\\'));
        let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
        assert_eq!(missing(&refs), Vec::<String>::new());
    }

    #[test]
    fn french_chosen_and_filled() {
        set_language("fr-FR");
        assert_eq!(tr("Lock Cleis"), "Verrouiller Cleis");
        assert_eq!(crate::trf!("Seen {} times", 3), "Vu 3 fois");
        set_language("en");
        assert_eq!(tr("Lock Cleis"), "Lock Cleis");
    }
}
