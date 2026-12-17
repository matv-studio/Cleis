//! "Changed on two devices" (mockup 78k): a sync keeps the newer copy of an item whole, so the
//! phone keeps, sealed in the vault, how each item it changed looked before (its base, until
//! the change reached the place or the organization). After a sync brought another device's
//! copy, field by field: what only the phone changed is written back into it; what both changed
//! differently is one question, the newest first; what only the other side changed stays.

use crate::app::{MobileApp, Session};
use crate::i18n::tr;
use crate::theme::*;
use crate::ui;
use cleis_core::{Entry, EntryId};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, SharedString, TestSupportExt, div, px};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The fields compared, by key and name.
pub const FIELDS: [(&str, &str); 6] = [
    ("name", "Name"),
    ("username", "Username"),
    ("password", "Password"),
    ("website", "Website"),
    ("totp", "2FA key"),
    ("notes", "Notes"),
];

fn get(e: &Entry, key: &str) -> String {
    use cleis_core::edit::{self, Field};
    match key {
        "name" => e.name.clone(),
        "username" => e.username.clone(),
        "password" => e.password.clone(),
        "website" => e.urls.first().cloned().unwrap_or_default(),
        "totp" => e.totp.as_ref().map(edit::totp_text).unwrap_or_default(),
        "notes" => edit::text(e, Field::Notes),
        _ => String::new(),
    }
}

fn set(e: &mut Entry, key: &str, v: &str) {
    use cleis_core::edit::{self, Field};
    let f = match key {
        "name" => Field::Name,
        "username" => Field::Username,
        "password" => Field::Password,
        "website" => Field::Website,
        "totp" => Field::Totp,
        _ => Field::Notes,
    };
    let _ = edit::apply(e, f, v, "EUR");
}

/// A field changed on both sides: the phone's value and the other device's, and when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conflict {
    pub entry: EntryId,
    pub field: String,
    pub mine: String,
    pub mine_at: i64,
    pub theirs: String,
    pub theirs_at: i64,
}

fn base_key(device: &str) -> String {
    format!("phone_base:{device}")
}

fn conflicts_key(device: &str) -> String {
    format!("phone_conflicts:{device}")
}

/// The items' bases kept in the vault (sealed), by id.
pub fn bases(s: &Session, device: &str) -> BTreeMap<String, Entry> {
    s.vault
        .org_setting::<BTreeMap<String, Entry>>(&base_key(device))
        .ok()
        .flatten()
        .unwrap_or_default()
}

pub fn conflicts(s: &Session, device: &str) -> Vec<Conflict> {
    s.vault
        .org_setting::<Vec<Conflict>>(&conflicts_key(device))
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// The item as it was before the phone first changed it since the last sync.
pub fn keep_base(s: &Session, device: &str, before: &Entry) {
    let mut b = bases(s, device);
    let key = before.id.to_string();
    if let std::collections::btree_map::Entry::Vacant(v) = b.entry(key) {
        v.insert(before.clone());
        let _ = s.vault.set_org_setting(&base_key(device), &b);
    }
}

/// Compares, after a sync: `mine` the phone's copies before it, `now` the copies after it.
/// Returns the items to write back (the phone's changes merged in) and the new conflicts; the
/// bases of the items the sync settled are dropped.
pub fn settle(
    bases: &mut BTreeMap<String, Entry>,
    mine: &[Entry],
    now: &[Entry],
) -> (Vec<Entry>, Vec<Conflict>) {
    let mut write = vec![];
    let mut found = vec![];
    let ids: Vec<String> = bases.keys().cloned().collect();
    for id in ids {
        let Some(base) = bases.get(&id) else { continue };
        let Some(m) = mine.iter().find(|e| e.id.to_string() == id) else {
            bases.remove(&id);
            continue;
        };
        let Some(n) = now.iter().find(|e| e.id.to_string() == id) else {
            // Gone from the vault (deleted elsewhere): nothing to merge.
            bases.remove(&id);
            continue;
        };
        if n.updated == m.updated {
            // The phone's copy is the one kept: nothing came over it.
            continue;
        }
        let mut merged = n.clone();
        let mut changed = false;
        for (key, _) in FIELDS {
            let (b, me, them) = (get(base, key), get(m, key), get(n, key));
            if me == b || me == them {
                continue;
            }
            if them == b {
                set(&mut merged, key, &me);
                changed = true;
            } else {
                found.push(Conflict {
                    entry: n.id,
                    field: key.to_owned(),
                    mine: me,
                    mine_at: m.updated,
                    theirs: them,
                    theirs_at: n.updated,
                });
            }
        }
        if changed {
            merged.touch(None);
            write.push(merged);
        }
        bases.remove(&id);
    }
    (write, found)
}

impl MobileApp {
    /// The phone's copies of the items it changed, before a sync.
    pub fn conflict_snapshot(&mut self) -> Vec<Entry> {
        let device = crate::org::phone_device(&self.path);
        let Some(s) = self.session() else {
            return vec![];
        };
        let b = bases(s, &device);
        s.entries
            .iter()
            .filter(|e| b.contains_key(&e.id.to_string()))
            .cloned()
            .collect()
    }

    /// After a sync brought other copies: the phone's changes merged back, the questions kept.
    pub fn follow_conflicts(&mut self, mine: Vec<Entry>, cx: &mut Context<Self>) {
        let device = crate::org::phone_device(&self.path);
        let Some(s) = self.session() else { return };
        let mut b = bases(s, &device);
        if b.is_empty() {
            return;
        }
        let (write, found) = settle(&mut b, &mine, &s.entries);
        let _ = s.vault.set_org_setting(&base_key(&device), &b);
        for e in write {
            let _ = s.vault.put_entry(&e);
            if let Some(x) = s.entries.iter_mut().find(|x| x.id == e.id) {
                *x = e;
            }
            s.dirty = true;
        }
        if !found.is_empty() {
            let mut all = conflicts(s, &device);
            for c in found {
                all.retain(|x| !(x.entry == c.entry && x.field == c.field));
                all.push(c);
            }
            let _ = s.vault.set_org_setting(&conflicts_key(&device), &all);
            s.conflicts = all;
        }
        cx.notify();
    }

    /// One value kept (78k "Keep this one"): written into the item, the question gone.
    pub fn keep_value(&mut self, entry: EntryId, field: &str, mine: bool, cx: &mut Context<Self>) {
        let device = crate::org::phone_device(&self.path);
        let Some(s) = self.session() else { return };
        let mut all = conflicts(s, &device);
        let Some(c) = all
            .iter()
            .find(|c| c.entry == entry && c.field == field)
            .cloned()
        else {
            return;
        };
        all.retain(|x| !(x.entry == entry && x.field == field));
        let _ = s.vault.set_org_setting(&conflicts_key(&device), &all);
        s.conflicts = all;
        let Some(mut e) = s.entries.iter().find(|e| e.id == entry).cloned() else {
            cx.notify();
            return;
        };
        let v = if mine { c.mine } else { c.theirs };
        if get(&e, field) != v {
            set(&mut e, field, &v);
            e.touch(None);
            self.save_entry(e, Some("Kept"), cx);
        } else {
            self.say(tr("Kept"), cx);
        }
        if let Some(s) = self.session() {
            s.conflict_pick.clear();
        }
    }
}

fn clock(ts: i64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|d| {
            if d.date_naive() == chrono::Local::now().date_naive() {
                crate::trf!("today {}", d.format("%H:%M"))
            } else {
                d.format("%b %-d, %H:%M").to_string()
            }
        })
        .unwrap_or_default()
}

/// The banner of an item changed on two devices (opens the question).
pub fn banner(s: &Session, e: &Entry, _t: &Tokens, cx: &mut Context<MobileApp>) -> Option<Div> {
    if !s.conflicts.iter().any(|c| c.entry == e.id) {
        return None;
    }
    Some(
        div().child(
            div()
                .id("m-conflict-banner")
                .mx(px(14.))
                .mt(px(10.))
                .px(px(12.))
                .py(px(10.))
                .rounded(RADIUS)
                .bg(gpui_kit::rgb(LINK).opacity(0.16))
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(TEXT_SM)
                .text_color(gpui_kit::rgb(LINK))
                .cursor_pointer()
                .child(crate::app::icon("cloud", 14., gpui_kit::rgb(LINK).into()))
                .child(div().flex_1().child(tr("Changed on two devices")))
                .child(crate::app::icon(
                    "chevronR",
                    12.,
                    gpui_kit::rgb(LINK).into(),
                ))
                .on_click(cx.listener(|this, _, _, cx| this.set(cx, |s| s.conflict_open = true)))
                .test_support(),
        ),
    )
}

/// The question (78k "Changed twice"): each field changed on both sides, the newest first, one
/// ticked; "Keep this one".
pub fn conflict_screen(s: &Session, e: &Entry, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let mine: Vec<&Conflict> = s.conflicts.iter().filter(|c| c.entry == e.id).collect();
    let mut body = div()
        .id("m-conflict-body")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .restrict_scroll_to_axis();
    let id = e.id;
    let first = mine.first().map(|c| c.field.clone());
    for c in &mine {
        let name = FIELDS
            .iter()
            .find(|(k, _)| *k == c.field)
            .map_or(c.field.as_str(), |(_, n)| *n);
        // The newest first, ticked unless the other was chosen.
        let newest_mine = c.mine_at >= c.theirs_at;
        let pick_mine = s
            .conflict_pick
            .get(&c.field)
            .copied()
            .unwrap_or(newest_mine);
        let secret = c.field == "password";
        let opt = |key: &str, value: &str, at: i64, from: &str, on: bool, is_mine: bool| {
            let field = c.field.clone();
            div()
                .id(SharedString::from(format!("m-conflict-{}-{key}", c.field)))
                .px(px(14.))
                .py(px(10.))
                .flex()
                .items_center()
                .gap(px(12.))
                .border_b_1()
                .border_color(t.line)
                .cursor_pointer()
                .child(
                    div()
                        .size(px(20.))
                        .flex_none()
                        .rounded_full()
                        .border_1()
                        .border_color(if on { t.accent } else { t.line_strong })
                        .when(on, |d| d.bg(t.accent))
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(on, |d| {
                            d.child(crate::app::icon("check", 12., gpui_kit::white()))
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .truncate()
                                .when(secret, |d| d.font_family("Geist Mono"))
                                .child(value.to_owned()),
                        )
                        .child(
                            div()
                                .text_size(TEXT_SM)
                                .text_color(t.faint)
                                .child(format!("{from} · {}", clock(at))),
                        ),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let f = field.clone();
                    this.set(cx, |s| {
                        s.conflict_pick.insert(f, is_mine);
                    })
                }))
                .test_support()
        };
        let a = opt("mine", &c.mine, c.mine_at, "This phone", pick_mine, true);
        let b = opt(
            "theirs",
            &c.theirs,
            c.theirs_at,
            "Another device",
            !pick_mine,
            false,
        );
        let group = if newest_mine {
            ui::group(t).child(a).child(b)
        } else {
            ui::group(t).child(b).child(a)
        };
        body = body.child(ui::section(name, t)).child(group);
    }
    body = body.child(
        div()
            .px(px(18.))
            .pt(px(10.))
            .text_size(TEXT_SM)
            .text_color(t.faint)
            .child(tr("Other fields merged on their own.")),
    );
    let field = first.unwrap_or_default();
    let pick_mine = mine
        .first()
        .map(|c| {
            s.conflict_pick
                .get(&c.field)
                .copied()
                .unwrap_or(c.mine_at >= c.theirs_at)
        })
        .unwrap_or(true);
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(ui::back("m-conflict-back", &e.name, t, cx, |this, cx| {
            this.set(cx, |s| s.conflict_open = false)
        }))
        .child(
            div()
                .mx(px(14.))
                .px(px(12.))
                .py(px(10.))
                .rounded(RADIUS)
                .bg(gpui_kit::rgb(LINK).opacity(0.16))
                .text_size(TEXT_SM)
                .text_color(gpui_kit::rgb(LINK))
                .child(tr("Changed on two devices")),
        )
        .child(body)
        .child(
            div().pb(px(12.)).child(
                ui::wide("m-conflict-keep", tr("Keep this one"), true, t)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.keep_value(id, &field, pick_mine, cx);
                        let left = this
                            .session()
                            .is_some_and(|s| s.conflicts.iter().any(|c| c.entry == id));
                        if !left {
                            this.set(cx, |s| s.conflict_open = false);
                        }
                    }))
                    .test_support(),
            ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_merged_and_asked() {
        let sp = cleis_core::SpaceId::new();
        let mut base = Entry::new(sp, "Figma");
        base.username = "design@example-studio.com".into();
        base.password = "Figma-2025!".into();
        base.updated = 100;
        // The phone changed the username and the password; the computer the password and
        // the notes.
        let mut mine = base.clone();
        mine.username = "lea@example-studio.com".into();
        mine.password = "m7#Qe-Lp2v!x9Rt".into();
        mine.updated = 200;
        let mut theirs = base.clone();
        theirs.password = "Figma-2026!".into();
        theirs.notes = "Workspace admin: Lea".into();
        theirs.updated = 210;
        let mut bases = BTreeMap::new();
        bases.insert(base.id.to_string(), base.clone());
        let (write, found) = settle(&mut bases, &[mine], &[theirs]);
        assert!(bases.is_empty());
        assert_eq!(write.len(), 1);
        assert_eq!(write[0].username, "lea@example-studio.com");
        assert_eq!(write[0].notes, "Workspace admin: Lea");
        assert_eq!(write[0].password, "Figma-2026!", "asked, not chosen");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].field, "password");
        assert_eq!(found[0].mine, "m7#Qe-Lp2v!x9Rt");
    }
}
