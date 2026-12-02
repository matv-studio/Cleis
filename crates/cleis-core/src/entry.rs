//! Vault entries (logins, subscriptions, secrets).

use crate::column::{ColumnDef, ColumnKind, Value};
use crate::formula::{FormulaError, Num, Row};
use crate::ids::{ColumnId, EntryId, MemberId, SpaceId, Timestamp, now};
use crate::money::{Money, Period};
use crate::totp::Totp;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use zeroize::{Zeroize, ZeroizeOnDrop};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Subscription {
    #[default]
    None,
    Active,
    Free,
    RenewSoon,
    Pending,
    Off,
}

impl Subscription {
    pub fn id(self) -> &'static str {
        match self {
            Subscription::None => "",
            Subscription::Active => "active",
            Subscription::Free => "free",
            Subscription::RenewSoon => "renew_soon",
            Subscription::Pending => "pending",
            Subscription::Off => "off",
        }
    }
}

/// One subscription of an item (D-121, mockup 53a): a service often bills several (Cloudflare:
/// Workers and each domain name). The first is kept in the item's own fields
/// ([`Entry::subscription`], [`Entry::price`]…, named by [`Entry::plan_name`]), the others in
/// [`Entry::more_plans`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default)]
    pub subscription: Subscription,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<Money>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub licenses: Option<u32>,
    /// ISO date `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renewal: Option<String>,
}

impl Plan {
    /// Nothing filled in (a name alone counts as nothing).
    pub fn is_empty(&self) -> bool {
        self.subscription == Subscription::None
            && self.price.is_none()
            && self.licenses.is_none()
            && self.renewal.is_none()
    }

    /// Its state as shown (D-120): see [`Entry::status_on`].
    pub fn status_on(&self, today: i64) -> Subscription {
        match self.subscription {
            Subscription::Active | Subscription::RenewSoon => {
                let window = renew_soon_days(self.price.as_ref().and_then(|p| p.period));
                match self.renewal.as_deref().and_then(iso_days) {
                    Some(d) if (0..=window).contains(&(d - today)) => Subscription::RenewSoon,
                    Some(_) => Subscription::Active,
                    // "Renew soon" chosen by hand before 0.2.5, without a date: active.
                    None => Subscription::Active,
                }
            }
            s => s,
        }
    }

    /// D-122: the renewal date moved past `today` by whole billing periods, when it has
    /// passed on a running subscription billed per month, quarter or year (`None`: nothing to
    /// move). "Renew soon" then comes back at the next cycle.
    pub fn rolled_renewal(&self, today: i64) -> Option<String> {
        if !matches!(
            self.subscription,
            Subscription::Active | Subscription::RenewSoon
        ) {
            return None;
        }
        let months = match self.price.as_ref()?.period? {
            Period::Month => 1,
            Period::Quarter => 3,
            Period::Year => 12,
            Period::OneTime => return None,
        };
        let r = self.renewal.as_deref()?;
        if iso_days(r)? >= today {
            return None;
        }
        // From the stored date each time (31 Jan → 28 Feb → 31 Mar), never past the day kept.
        (1..=1200)
            .map(|k| add_months(r, k * months))
            .find(|d| d.as_deref().and_then(iso_days).is_some_and(|d| d >= today))
            .flatten()
    }

    /// What it costs over a year, licenses counted (one-time and unknown periods once).
    pub fn yearly_cents(&self) -> Option<i64> {
        self.price
            .as_ref()
            .map(|p| p.yearly_cents() * i64::from(self.licenses.unwrap_or(1)))
    }
    /// Whether it is paid for now (01/12/2026): an Off or Pending subscription is not in the
    /// totals of the list, nor one set to None with a price typed (D-184).
    pub fn counts(&self) -> bool {
        !matches!(
            self.subscription,
            Subscription::None | Subscription::Off | Subscription::Pending
        )
    }
}

impl Subscription {
    /// How much it needs attention, for the state shown for several subscriptions (D-121):
    /// Renew soon, then Active, Pending, Free, Off.
    pub fn urgency(self) -> u8 {
        match self {
            Subscription::RenewSoon => 5,
            Subscription::Active => 4,
            Subscription::Pending => 3,
            Subscription::Free => 2,
            Subscription::Off => 1,
            Subscription::None => 0,
        }
    }
}

/// Days before the renewal date when an active subscription shows "Renew soon" (D-120,
/// changed the same day): a week for a monthly one, two for a quarterly one, three for a yearly
/// one (or when the period is not known).
pub fn renew_soon_days(period: Option<Period>) -> i64 {
    match period {
        Some(Period::Month) => 7,
        Some(Period::Quarter) => 14,
        Some(Period::Year | Period::OneTime) | None => 21,
    }
}

/// Days since 1970-01-01 of an ISO date `YYYY-MM-DD` (proleptic Gregorian calendar, H. Hinnant's
/// `days_from_civil`).
pub fn iso_days(iso: &str) -> Option<i64> {
    let mut it = iso.trim().splitn(3, '-');
    let y: i64 = it.next()?.parse().ok()?;
    let m: i64 = it.next()?.parse().ok()?;
    let d: i64 = it.next()?.get(..2)?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// An ISO date `k` months later, the day kept or the month's last (31 Jan + 1 → 28 Feb).
pub fn add_months(iso: &str, k: i64) -> Option<String> {
    let mut it = iso.trim().splitn(3, '-');
    let y: i64 = it.next()?.parse().ok()?;
    let m: i64 = it.next()?.parse().ok()?;
    let d: u32 = it.next()?.get(..2)?.parse().ok()?;
    let total = y * 12 + (m - 1) + k;
    let (y, m) = (total.div_euclid(12), total.rem_euclid(12) + 1);
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let last = match m {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    Some(format!("{y:04}-{m:02}-{:02}", d.min(last)))
}

/// Today, in days since 1970-01-01 (UTC).
pub fn today_days() -> i64 {
    crate::now().div_euclid(86_400)
}

/// A desktop application recognised for autofill (D-31).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkedApp {
    /// Executable file name on Windows (`Figma.exe`) or bundle id on macOS.
    pub program: String,
    pub display_name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct PasswordHistory {
    pub password: String,
    #[zeroize(skip)]
    pub replaced_at: Timestamp,
    #[zeroize(skip)]
    pub replaced_by: Option<MemberId>,
}

/// One of the single-use codes a site gives with two-step verification (D-102, mockup 47f).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct RecoveryCode {
    pub code: String,
    /// Spent: kept, struck through.
    #[serde(default)]
    #[zeroize(skip)]
    pub used: bool,
}

/// The codes in a site's text: one per line, or separated by spaces, commas or semicolons
/// (`r4tq-1kd9 v8bn-3sz0`). Numbering (`1.`, `2)`) and duplicates are left out.
pub fn parse_recovery_codes(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for raw in text.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
        let c = raw.trim_matches(|c: char| matches!(c, '"' | '\'' | '•' | '·'));
        // "1." / "2)" before a code: a list's numbering, not a code.
        if c.is_empty()
            || (c.len() <= 3
                && c.trim_end_matches(['.', ')', ':'])
                    .chars()
                    .all(|d| d.is_ascii_digit()))
        {
            continue;
        }
        if c.chars().count() < 4 {
            continue;
        }
        if !out.iter().any(|o| o == c) {
            out.push(c.to_owned());
        }
    }
    out
}

/// The product keys in a pasted text (D-119, mockup 52c): one per line; a list's numbering
/// (`1.`, `2)`) and duplicates are left out. A key may hold spaces ("XXXX XXXX XXXX").
pub fn parse_license_keys(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for line in text.lines() {
        let mut k = line.trim();
        // "1. ABCD-…" / "2) ABCD-…": the numbering goes.
        if let Some((n, rest)) = k.split_once(['.', ')'])
            && !n.is_empty()
            && n.len() <= 3
            && n.chars().all(|d| d.is_ascii_digit())
            && rest.starts_with(' ')
        {
            k = rest.trim();
        }
        let k = k.trim_matches(|c: char| matches!(c, '"' | '\'' | '•' | '·'));
        if k.chars().count() < 4 || out.iter().any(|o| o == k) {
            continue;
        }
        out.push(k.to_owned());
    }
    out
}

/// How one signs in to a site without its own password (D-113, mockup 50b): the account of
/// another service (Google, Microsoft, an SSO…), shown as a coloured label in the password's
/// place. The label is the user's: one of the presets or one made, of any colour.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignIn {
    pub label: String,
    /// A colour of the charter (`set`, `auto`, `ok`, `warn`, `danger`, `neutral`) or `#rrggbb`.
    pub color: String,
}

impl SignIn {
    pub fn new(label: &str, color: &str) -> Self {
        Self {
            label: label.trim().to_owned(),
            color: color.to_owned(),
        }
    }

    /// Same label, whatever the case or accents (`google` is `Google`).
    pub fn same(&self, label: &str) -> bool {
        crate::text::fold(&self.label) == crate::text::fold(label.trim())
    }
}

/// The colours a label can take besides one of one's own (the wheel): the charter's.
pub const SIGN_IN_TONES: [&str; 6] = ["set", "auto", "ok", "warn", "danger", "neutral"];

/// Labels offered before any is made (D-113). Google in its red-orange (asked 28/11/2026).
pub const SIGN_IN_PRESETS: [(&str, &str); 5] = [
    ("Google", "#e5683c"),
    ("Microsoft", "set"),
    ("Apple", "neutral"),
    ("GitHub", "auto"),
    ("SSO", "ok"),
];

/// The labels to choose from: one's own list (the presets until one is changed), then those
/// found on items and missing from it (made by another member of an organization), by name.
pub fn sign_in_labels<'a>(
    own: Option<&[SignIn]>,
    used: impl IntoIterator<Item = &'a SignIn>,
) -> Vec<SignIn> {
    let mut out: Vec<SignIn> = match own {
        Some(l) => l.to_vec(),
        None => SIGN_IN_PRESETS
            .iter()
            .map(|(n, c)| SignIn::new(n, c))
            .collect(),
    };
    let mut extra: Vec<SignIn> = vec![];
    for l in used {
        if !out.iter().chain(extra.iter()).any(|o| o.same(&l.label)) {
            extra.push(l.clone());
        }
    }
    extra.sort_by_key(|l| crate::text::fold(&l.label));
    out.extend(extra);
    out
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: EntryId,
    pub space: SpaceId,
    pub name: String,
    pub username: String,
    pub password: String,
    pub totp: Option<Totp>,
    pub urls: Vec<String>,
    pub notes: String,
    pub favorite: bool,
    pub subscription: Subscription,
    pub price: Option<Money>,
    pub licenses: Option<u32>,
    /// ISO date `YYYY-MM-DD`.
    pub renewal: Option<String>,
    pub linked_apps: Vec<LinkedApp>,
    /// Values of custom columns.
    pub fields: BTreeMap<ColumnId, Value>,
    pub password_history: Vec<PasswordHistory>,
    /// Recovery keys of the account (D-102).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recovery: Vec<RecoveryCode>,
    /// Signed in with another account rather than a password (D-113).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_in: Option<SignIn>,
    /// Product keys of the software or the service (D-119), in clear only in the sealed
    /// record.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub license_keys: Vec<String>,
    /// The name of the first subscription, shown once there are several (D-121).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub plan_name: String,
    /// The subscriptions after the first (D-121).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more_plans: Vec<Plan>,
    pub password_changed: Timestamp,
    pub created: Timestamp,
    pub updated: Timestamp,
    pub updated_by: Option<MemberId>,
}

impl Drop for Entry {
    fn drop(&mut self) {
        self.password.zeroize();
        self.license_keys.zeroize();
    }
}

impl Entry {
    pub fn new(space: SpaceId, name: impl Into<String>) -> Self {
        let t = now();
        Self {
            id: EntryId::new(),
            space,
            name: name.into(),
            username: String::new(),
            password: String::new(),
            totp: None,
            urls: vec![],
            notes: String::new(),
            favorite: false,
            subscription: Subscription::None,
            price: None,
            licenses: None,
            renewal: None,
            linked_apps: vec![],
            fields: BTreeMap::new(),
            password_history: vec![],
            recovery: vec![],
            sign_in: None,
            license_keys: vec![],
            plan_name: String::new(),
            more_plans: vec![],
            password_changed: t,
            created: t,
            updated: t,
            updated_by: None,
        }
    }

    /// Changes the password and keeps the previous one in the history (Inspector › History).
    pub fn set_password(&mut self, new: String, by: Option<MemberId>) {
        if new == self.password {
            return;
        }
        let t = now();
        if !self.password.is_empty() {
            self.password_history.push(PasswordHistory {
                password: std::mem::take(&mut self.password),
                replaced_at: t,
                replaced_by: by,
            });
        }
        self.password = new;
        self.password_changed = t;
        self.touch(by);
    }

    pub fn touch(&mut self, by: Option<MemberId>) {
        self.updated = now();
        self.updated_by = by;
    }

    /// Main website host, for matching browser tabs and icons.
    pub fn host(&self) -> Option<String> {
        self.urls.iter().find_map(|u| {
            let with_scheme = if u.contains("://") {
                u.clone()
            } else {
                format!("https://{u}")
            };
            url::Url::parse(&with_scheme)
                .ok()?
                .host_str()
                .map(|h| h.trim_start_matches("www.").to_owned())
        })
    }

    /// Text searched by the vault search box.
    pub fn search_text(&self) -> String {
        let mut s = format!("{} {} {}", self.name, self.username, self.notes);
        if let Some(l) = &self.sign_in {
            s.push(' ');
            s.push_str(&l.label);
        }
        for u in &self.urls {
            s.push(' ');
            s.push_str(u);
        }
        for v in self.fields.values() {
            if let Some(t) = v.as_text() {
                s.push(' ');
                s.push_str(t);
            }
        }
        s
    }

    /// Value of a column for formulas and sorting.
    pub fn cell(&self, col: &ColumnDef) -> Option<Value> {
        if !col.builtin {
            return self.fields.get(&col.id).cloned();
        }
        match col.id.0.as_str() {
            "name" => Some(Value::Text(self.name.clone())),
            "username" => Some(Value::Text(self.username.clone())),
            "subscription" => {
                let s = self.status();
                (s != Subscription::None).then(|| Value::Choice(s.id().into()))
            }
            // D-121: with several subscriptions, Price is their total cost (licenses
            // counted) in the first one's period, Licenses is left empty so that the yearly
            // cost adds them up, Renewal is the next date.
            "price" if !self.more_plans.is_empty() => {
                self.yearly_cents_total().map(|(sum, cur)| {
                    let period = self
                        .price
                        .as_ref()
                        .and_then(|p| p.period)
                        .filter(|p| *p != Period::OneTime)
                        .unwrap_or(Period::Year);
                    let per = period.per_year();
                    Value::Money(Money::new(
                        (sum as f64 / per as f64).round() as i64,
                        &cur,
                        Some(period),
                    ))
                })
            }
            "licenses" if !self.more_plans.is_empty() => None,
            "renewal" if !self.more_plans.is_empty() => {
                self.next_renewal_on(today_days()).map(Value::Date)
            }
            "price" => self.price.clone().map(Value::Money),
            "licenses" => self.licenses.map(|l| Value::Number(f64::from(l))),
            "renewal" => self.renewal.clone().map(Value::Date),
            "website" => self.urls.first().cloned().map(Value::Text),
            "notes" => Some(Value::Text(self.notes.clone())),
            // Sorted and searched by its label; the password itself is never a cell.
            "password" => self.sign_in.as_ref().map(|l| Value::Text(l.label.clone())),
            "recovery" => (!self.recovery.is_empty()).then(|| {
                let (left, all) = self.recovery_left();
                Value::Text(format!("{left} / {all}"))
            }),
            // D-119: how many keys, never the keys.
            "license_keys" => (!self.license_keys.is_empty())
                .then_some(Value::Number(self.license_keys.len() as f64)),
            _ => None,
        }
    }

    /// The subscription's state as shown (D-120): an active one whose renewal comes within
    /// [`renew_soon_days`] is "Renew soon" by itself, and "Active" again once the date has
    /// passed. Other states are as chosen.
    pub fn status_on(&self, today: i64) -> Subscription {
        // D-121: with several subscriptions, the one that needs attention most.
        self.plans()
            .iter()
            .map(|p| p.status_on(today))
            .max_by_key(|s| s.urgency())
            .unwrap_or(Subscription::None)
    }

    /// Its subscriptions, the first from the item's own fields (D-121).
    pub fn plans(&self) -> Vec<Plan> {
        let mut v = vec![self.first_plan()];
        v.extend(self.more_plans.iter().cloned());
        v
    }

    fn first_plan(&self) -> Plan {
        Plan {
            name: self.plan_name.clone(),
            subscription: self.subscription,
            price: self.price.clone(),
            licenses: self.licenses,
            renewal: self.renewal.clone(),
        }
    }

    /// Changes subscription `i` (0: the item's own fields).
    pub fn with_plan<R>(&mut self, i: usize, f: impl FnOnce(&mut Plan) -> R) -> Option<R> {
        if i == 0 {
            let mut p = self.first_plan();
            let r = f(&mut p);
            self.set_first_plan(p);
            Some(r)
        } else {
            self.more_plans.get_mut(i - 1).map(f)
        }
    }

    fn set_first_plan(&mut self, p: Plan) {
        self.plan_name = p.name;
        self.subscription = p.subscription;
        self.price = p.price;
        self.licenses = p.licenses;
        self.renewal = p.renewal;
    }

    /// Removes subscription `i`; the next one takes the first's place.
    pub fn remove_plan(&mut self, i: usize) {
        if i == 0 {
            let next = if self.more_plans.is_empty() {
                Plan::default()
            } else {
                self.more_plans.remove(0)
            };
            self.set_first_plan(next);
        } else if i <= self.more_plans.len() {
            self.more_plans.remove(i - 1);
        }
    }

    /// D-122: moves the passed renewal dates of its running subscriptions to the next cycle;
    /// whether anything changed.
    pub fn roll_renewals(&mut self, today: i64) -> bool {
        let mut changed = false;
        for i in 0..=self.more_plans.len() {
            let next = self.plans().get(i).and_then(|p| p.rolled_renewal(today));
            if let Some(next) = next {
                self.with_plan(i, |p| p.renewal = Some(next));
                changed = true;
            }
        }
        changed
    }

    /// All its subscriptions over a year, in the first's currency (D-121).
    pub fn yearly_cents_total(&self) -> Option<(i64, String)> {
        let plans = self.plans();
        let cur = plans
            .iter()
            .find_map(|p| p.price.as_ref())?
            .currency
            .clone();
        let sum = plans
            .iter()
            .filter(|p| p.price.as_ref().is_some_and(|m| m.currency == cur))
            .filter_map(Plan::yearly_cents)
            .sum();
        Some((sum, cur))
    }

    /// What its running subscriptions cost over a year (Off and Pending left out), in the
    /// first priced one's currency: the totals of the list (01/12/2026).
    pub fn running_yearly_cents(&self) -> Option<(i64, String)> {
        let plans: Vec<Plan> = self.plans().into_iter().filter(Plan::counts).collect();
        let cur = plans
            .iter()
            .find_map(|p| p.price.as_ref())?
            .currency
            .clone();
        let sum = plans
            .iter()
            .filter(|p| p.price.as_ref().is_some_and(|m| m.currency == cur))
            .filter_map(Plan::yearly_cents)
            .sum();
        Some((sum, cur))
    }

    /// The next renewal among its subscriptions (the latest passed one when none is ahead).
    pub fn next_renewal_on(&self, today: i64) -> Option<String> {
        let mut dates: Vec<(i64, String)> = self
            .plans()
            .into_iter()
            .filter_map(|p| p.renewal)
            .filter_map(|r| iso_days(&r).map(|d| (d, r)))
            .collect();
        dates.sort();
        dates
            .iter()
            .find(|(d, _)| *d >= today)
            .or(dates.last())
            .map(|(_, r)| r.clone())
    }

    /// [`Entry::status_on`] today.
    pub fn status(&self) -> Subscription {
        self.status_on(today_days())
    }

    /// Signs in with its own password (not with another account, D-113): the password
    /// counts for the health report and is typed by autofill.
    pub fn uses_password(&self) -> bool {
        self.sign_in.is_none() && !self.password.is_empty()
    }

    /// Unused recovery codes, and all of them.
    pub fn recovery_left(&self) -> (usize, usize) {
        (
            self.recovery.iter().filter(|c| !c.used).count(),
            self.recovery.len(),
        )
    }

    /// Adds the codes not kept yet; returns how many were added.
    pub fn add_recovery(&mut self, codes: Vec<String>) -> usize {
        let mut n = 0;
        for c in codes {
            if !self.recovery.iter().any(|r| r.code == c) {
                self.recovery.push(RecoveryCode {
                    code: c,
                    used: false,
                });
                n += 1;
            }
        }
        n
    }

    /// Adds the license keys not kept yet; returns how many were added.
    pub fn add_license_keys(&mut self, keys: Vec<String>) -> usize {
        let mut n = 0;
        for k in keys {
            if !self.license_keys.contains(&k) {
                self.license_keys.push(k);
                n += 1;
            }
        }
        n
    }

    /// Computes a formula column for this entry.
    pub fn compute(&self, expr: &str, columns: &[ColumnDef]) -> Result<Option<Num>, FormulaError> {
        struct R<'a>(&'a Entry, &'a [ColumnDef]);
        impl Row for R<'_> {
            fn get(&self, name: &str) -> Result<Option<Num>, FormulaError> {
                let f = crate::text::fold(name);
                let col = self
                    .1
                    .iter()
                    .find(|c| crate::text::fold(&c.name) == f)
                    .ok_or_else(|| FormulaError::UnknownColumn(name.to_owned()))?;
                if let ColumnKind::Formula { .. } = col.kind {
                    return Err(FormulaError::UnknownColumn(name.to_owned()));
                }
                Ok(match self.0.cell(col) {
                    Some(Value::Number(n)) => Some(Num::plain(n)),
                    Some(Value::Money(m)) => Some(Num {
                        value: m.cents as f64 / 100.0,
                        currency: Some(m.currency.clone()),
                        per_year: m.period.map(|p| p.per_year() as f64),
                    }),
                    Some(Value::Text(t)) => t.trim().replace(',', ".").parse().ok().map(Num::plain),
                    _ => None,
                })
            }
        }
        crate::formula::eval(expr, &R(self, columns))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::default_vault_columns;
    use crate::money::Period;

    #[test]
    fn yearly_cost_column() {
        let cols = default_vault_columns("EUR");
        let mut e = Entry::new(SpaceId::new(), "Figma");
        e.price = Some(Money::new(1500, "EUR", Some(Period::Month)));
        e.licenses = Some(4);
        let ColumnKind::Formula { expr } =
            &cols.iter().find(|c| c.id.0 == "yearly_cost").unwrap().kind
        else {
            panic!()
        };
        let v = e.compute(expr, &cols).unwrap().unwrap();
        assert_eq!(v.value, 720.0);
        e.licenses = None;
        assert_eq!(e.compute(expr, &cols).unwrap().unwrap().value, 180.0);
        e.price = None;
        assert_eq!(e.compute(expr, &cols).unwrap(), None);
    }

    #[test]
    fn password_history_and_host() {
        let mut e = Entry::new(SpaceId::new(), "OVHcloud");
        e.set_password("first".into(), None);
        e.set_password("second".into(), None);
        e.set_password("second".into(), None);
        assert_eq!(e.password_history.len(), 1);
        assert_eq!(e.password_history[0].password, "first");
        e.urls = vec!["www.ovhcloud.com/fr/".into()];
        assert_eq!(e.host().as_deref(), Some("ovhcloud.com"));
    }
}

#[cfg(test)]
mod sign_in_tests {
    use super::*;

    #[test]
    fn labels_presets_own_and_found() {
        let presets = sign_in_labels(None, []);
        assert_eq!(presets[0], SignIn::new("Google", "#e5683c"));
        assert_eq!(presets.len(), SIGN_IN_PRESETS.len());
        let okta = SignIn::new("Okta", "#7c5cff");
        let google = SignIn::new("google", "danger");
        // Found on items: added once, after the list, by name; a preset is not added twice.
        let all = sign_in_labels(
            None,
            [&okta, &google, &SignIn::new("LinkedIn", "set"), &okta],
        );
        let names: Vec<_> = all.iter().map(|l| l.label.as_str()).collect();
        assert_eq!(
            names,
            [
                "Google",
                "Microsoft",
                "Apple",
                "GitHub",
                "SSO",
                "LinkedIn",
                "Okta"
            ]
        );
        // One's own list replaces the presets.
        let own = vec![SignIn::new("Okta", "#7c5cff")];
        assert_eq!(sign_in_labels(Some(&own), []), own);
        assert!(SignIn::new(" Google ", "set").same("GOOGLE"));
    }

    #[test]
    fn a_sign_in_replaces_the_password() {
        let mut e = Entry::new(SpaceId::new(), "Canva");
        e.password = "kept-from-before".into();
        assert!(e.uses_password());
        e.sign_in = Some(SignIn::new("Google", "#e5683c"));
        assert!(!e.uses_password());
        assert!(e.search_text().contains("Google"));
        // Older vaults have no such field.
        let mut v = serde_json::to_value(&e).unwrap();
        assert_eq!(v["sign_in"]["label"], "Google");
        v.as_object_mut().unwrap().remove("sign_in");
        let back: Entry = serde_json::from_value(v).unwrap();
        assert_eq!(back.sign_in, None);
    }
}

#[cfg(test)]
mod plan_tests {
    use super::*;
    use crate::column::default_vault_columns;

    /// D-121 (mockup 53a): Cloudflare's Workers plan and a domain name.
    /// 01/12/2026: an Off or Pending subscription is not in the list's totals.
    #[test]
    fn totals_leave_out_off_and_pending() {
        let mut e = Entry::new(SpaceId::new(), "Cloudflare");
        e.subscription = Subscription::Off;
        e.price = Some(Money::new(500, "EUR", Some(Period::Month)));
        assert_eq!(e.running_yearly_cents(), None);
        e.subscription = Subscription::Pending;
        assert_eq!(e.running_yearly_cents(), None);
        e.more_plans.push(Plan {
            name: "example-studio.com".into(),
            subscription: Subscription::Active,
            price: Some(Money::new(1044, "EUR", Some(Period::Year))),
            licenses: None,
            renewal: None,
        });
        assert_eq!(e.running_yearly_cents(), Some((1044, "EUR".into())));
        e.subscription = Subscription::Active;
        assert_eq!(e.running_yearly_cents(), Some((7044, "EUR".into())));
        // D-184: a price typed with the subscription at None is not counted either.
        let mut one = Entry::new(SpaceId::new(), "Font");
        one.price = Some(Money::new(3000, "EUR", Some(Period::Year)));
        assert_eq!(one.running_yearly_cents(), None);
        one.subscription = Subscription::Active;
        assert_eq!(one.running_yearly_cents(), Some((3000, "EUR".into())));
    }

    #[test]
    fn several_subscriptions() {
        let cols = default_vault_columns("EUR");
        let col = |id: &str| cols.iter().find(|c| c.id.0 == id).unwrap();
        let mut e = Entry::new(SpaceId::new(), "Cloudflare");
        e.subscription = Subscription::Active;
        e.price = Some(Money::new(500, "EUR", Some(Period::Month)));
        e.renewal = Some("2999-12-12".into());
        e.more_plans.push(Plan {
            name: "example-studio.com".into(),
            subscription: Subscription::Active,
            price: Some(Money::new(1044, "EUR", Some(Period::Year))),
            licenses: None,
            renewal: Some("2999-03-02".into()),
        });
        assert_eq!(e.yearly_cents_total(), Some((7044, "EUR".into())));
        assert_eq!(
            e.cell(col("price")),
            Some(Value::Money(Money::new(587, "EUR", Some(Period::Month))))
        );
        assert_eq!(e.cell(col("licenses")), None);
        assert_eq!(
            e.cell(col("renewal")),
            Some(Value::Date("2999-03-02".into()))
        );
        let ColumnKind::Formula { expr } = &col("yearly_cost").kind else {
            panic!()
        };
        let y = e.compute(expr, &cols).unwrap().unwrap();
        assert!((y.value - 70.44).abs() < 0.011, "{}", y.value);
        // The most urgent state shows: the domain renews within 30 days.
        let today = iso_days("2999-02-20").unwrap();
        assert_eq!(e.status_on(today), Subscription::RenewSoon);
        // Removing the first: the domain takes its place, with its name.
        e.with_plan(0, |p| p.name = "Workers Paid".into());
        assert_eq!(e.plan_name, "Workers Paid");
        e.remove_plan(0);
        assert_eq!(
            (e.plan_name.as_str(), e.more_plans.len()),
            ("example-studio.com", 0)
        );
        assert_eq!(e.price.as_ref().unwrap().cents, 1044);
        // Older records have neither field.
        let mut v = serde_json::to_value(&e).unwrap();
        v.as_object_mut().unwrap().remove("plan_name");
        let back: Entry = serde_json::from_value(v).unwrap();
        assert!(back.plan_name.is_empty() && back.more_plans.is_empty());
    }
}

#[cfg(test)]
mod roll_tests {
    use super::*;

    /// D-122: a passed renewal moves on by whole periods.
    #[test]
    fn renewal_moves_to_the_next_cycle() {
        assert_eq!(add_months("2026-01-31", 1).as_deref(), Some("2026-02-28"));
        assert_eq!(add_months("2024-01-31", 1).as_deref(), Some("2024-02-29"));
        assert_eq!(add_months("2026-11-15", 3).as_deref(), Some("2027-02-15"));
        let today = iso_days("2026-11-28").unwrap();
        let mut e = Entry::new(SpaceId::new(), "Figma");
        e.subscription = Subscription::Active;
        e.price = Some(Money::new(1500, "EUR", Some(Period::Month)));
        e.renewal = Some("2026-09-03".into());
        assert!(e.roll_renewals(today));
        assert_eq!(e.renewal.as_deref(), Some("2026-12-03"));
        assert_eq!(
            e.status_on(today),
            Subscription::RenewSoon,
            "the next cycle"
        );
        assert!(!e.roll_renewals(today), "ahead: kept");
        // Today itself is not passed.
        e.renewal = Some("2026-11-28".into());
        assert!(!e.roll_renewals(today));
        // Yearly, on the second subscription; stopped or one-time ones stay.
        e.more_plans.push(Plan {
            subscription: Subscription::Active,
            price: Some(Money::new(1044, "EUR", Some(Period::Year))),
            renewal: Some("2025-03-02".into()),
            ..Plan::default()
        });
        assert!(e.roll_renewals(today));
        assert_eq!(e.more_plans[0].renewal.as_deref(), Some("2027-03-02"));
        e.subscription = Subscription::Off;
        e.renewal = Some("2026-01-01".into());
        assert!(!e.roll_renewals(today));
        e.subscription = Subscription::Active;
        e.price = Some(Money::new(1500, "EUR", Some(Period::OneTime)));
        assert!(!e.roll_renewals(today));
    }
}

#[cfg(test)]
mod status_tests {
    use super::*;

    #[test]
    fn renew_soon_by_itself() {
        assert_eq!(iso_days("1970-01-01"), Some(0));
        assert_eq!(iso_days("2026-11-28"), Some(20_785));
        assert_eq!(
            iso_days("2000-03-01").unwrap() - iso_days("2000-02-28").unwrap(),
            2
        );
        assert_eq!(iso_days("2026-13-01"), None);
        let today = iso_days("2026-11-28").unwrap();
        let mut e = Entry::new(SpaceId::new(), "Figma");
        e.subscription = Subscription::Active;
        assert_eq!(e.status_on(today), Subscription::Active, "no date");
        e.renewal = Some("2026-12-03".into());
        assert_eq!(e.status_on(today), Subscription::RenewSoon);
        e.renewal = Some("2026-11-28".into());
        assert_eq!(e.status_on(today), Subscription::RenewSoon, "today");
        e.renewal = Some("2026-12-19".into());
        assert_eq!(
            e.status_on(today),
            Subscription::RenewSoon,
            "21 days, no period: yearly"
        );
        e.renewal = Some("2026-12-20".into());
        assert_eq!(e.status_on(today), Subscription::Active, "22 days");
        // Monthly: a week before; quarterly: two.
        e.price = Some(Money::new(1500, "EUR", Some(Period::Month)));
        assert_eq!(e.status_on(today), Subscription::Active);
        e.renewal = Some("2026-12-05".into());
        assert_eq!(
            e.status_on(today),
            Subscription::RenewSoon,
            "7 days, monthly"
        );
        e.renewal = Some("2026-12-06".into());
        assert_eq!(e.status_on(today), Subscription::Active, "8 days, monthly");
        e.price = Some(Money::new(4500, "EUR", Some(Period::Quarter)));
        assert_eq!(
            e.status_on(today),
            Subscription::RenewSoon,
            "8 days, quarterly"
        );
        e.price = None;
        e.renewal = Some("2026-11-27".into());
        assert_eq!(e.status_on(today), Subscription::Active, "passed");
        e.subscription = Subscription::RenewSoon;
        assert_eq!(
            e.status_on(today),
            Subscription::Active,
            "passed, chosen by hand"
        );
        e.renewal = None;
        assert_eq!(e.status_on(today), Subscription::Active, "by hand, no date");
        e.renewal = Some("2026-12-03".into());
        e.subscription = Subscription::Off;
        assert_eq!(e.status_on(today), Subscription::Off);
    }
}

#[cfg(test)]
mod license_tests {
    use super::*;

    #[test]
    fn license_keys_pasted() {
        let t =
            "1. KT4WQ-9XB2M-7HD3P-2LZQ8\n2) 7HD3P KT4WQ 9XB2M\n\n  KT4WQ-9XB2M-7HD3P-2LZQ8 \nab";
        assert_eq!(
            parse_license_keys(t),
            ["KT4WQ-9XB2M-7HD3P-2LZQ8", "7HD3P KT4WQ 9XB2M"]
        );
        let mut e = Entry::new(SpaceId::new(), "Adobe");
        assert_eq!(e.add_license_keys(parse_license_keys(t)), 2);
        assert_eq!(e.add_license_keys(vec!["7HD3P KT4WQ 9XB2M".into()]), 0);
        let cols = crate::column::default_vault_columns("EUR");
        let c = cols.iter().find(|c| c.id.0 == "license_keys").unwrap();
        assert!(!c.visible);
        assert_eq!(e.cell(c), Some(Value::Number(2.)));
        // Older records have no keys.
        let mut v = serde_json::to_value(&e).unwrap();
        v.as_object_mut().unwrap().remove("license_keys");
        let back: Entry = serde_json::from_value(v).unwrap();
        assert!(back.license_keys.is_empty());
    }
}

#[cfg(test)]
mod recovery_tests {
    use super::*;

    #[test]
    fn codes_read_from_a_sites_text() {
        let t = "1. r4tq-1kd9\n2. v8bn-3sz0\n3) h6wl-5ce2; j1ux-7pa4, r4tq-1kd9\n\"k2m9 x8p1\"";
        assert_eq!(
            parse_recovery_codes(t),
            vec![
                "r4tq-1kd9",
                "v8bn-3sz0",
                "h6wl-5ce2",
                "j1ux-7pa4",
                "k2m9",
                "x8p1"
            ]
        );
        assert!(parse_recovery_codes("  , ; ").is_empty());
        let mut e = Entry::new(SpaceId::new(), "GitHub");
        assert_eq!(e.add_recovery(vec!["a1b2c3".into(), "d4e5f6".into()]), 2);
        assert_eq!(e.add_recovery(vec!["a1b2c3".into()]), 0, "kept once");
        e.recovery[0].used = true;
        assert_eq!(e.recovery_left(), (1, 2));
        // Older vaults have no codes: the field may be missing.
        let mut v = serde_json::to_value(&e).unwrap();
        v.as_object_mut().unwrap().remove("recovery");
        let back: Entry = serde_json::from_value(v).unwrap();
        assert!(back.recovery.is_empty());
    }
}
