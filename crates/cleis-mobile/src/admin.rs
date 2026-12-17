//! The organization from a phone (mockup 78h): an admin sees its members (one removed from
//! here), its spaces, its activity and the requests waiting (a member's new computer or a space
//! just given, approved with this phone's copies of the spaces' keys, D-193); policy,
//! encryption, server and backups stay on the computer. An item is shared with a member by a
//! copy in a space they open (58e).

use crate::app::{MobileApp, Session, Sheet, icon, sheet_line, sheet_title};
use crate::i18n::tr;
use crate::org::OrgLink;
use crate::theme::*;
use crate::ui;
use cleis_core::org::*;
use cleis_core::{EntryId, MemberId, SpaceId};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, SharedString, TestSupportExt, div, px};

/// A page of the organization's admin on the phone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdminPage {
    Members,
    Spaces,
    Activity,
    Requests,
}

/// Whether this member's role allows `p`.
pub fn can(o: &OrgLink, p: Perm) -> bool {
    let Some(st) = &o.state else { return false };
    st.roles
        .iter()
        .find(|r| r.id == st.me.role)
        .is_some_and(|r| r.can(p))
}

fn role_label(st: &State, id: &str) -> String {
    st.roles
        .iter()
        .find(|r| r.id == id)
        .map_or_else(|| id.to_owned(), |r| r.label().to_owned())
}

/// The requests this phone can answer: spaces given to a member's key (a new computer, a space
/// just shared) whose key this phone holds; reserved spaces wait for their owner (D-207).
pub fn requests(s: &Session, o: &OrgLink) -> Vec<Pending> {
    let Some(st) = &o.state else { return vec![] };
    st.pending
        .iter()
        .filter(|p| {
            st.spaces
                .iter()
                .find(|x| x.id == p.space)
                .is_some_and(|sv| !sv.reserved && s.vault.space_key(sv.id).is_some())
        })
        .cloned()
        .collect()
}

fn when(ts: i64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|d| d.format("%b %-d, %H:%M").to_string())
        .unwrap_or_default()
}

impl MobileApp {
    /// A member removed (Manage): out of the list at once, back with the next state if the
    /// server refuses. Its spaces are re-encrypted on a computer (as the computer says).
    pub fn revoke_member(&mut self, i: usize, member: MemberId, cx: &mut Context<Self>) {
        if let Some(o) = self.session().and_then(|s| s.orgs.get_mut(i)) {
            o.members.retain(|(m, _)| *m != member);
            if let Some(st) = o.state.as_mut() {
                st.members.retain(|m| m.id != member);
            }
        }
        self.set(cx, |s| s.sheet = None);
        self.org_call::<_, PushReply>(
            i,
            "/v1/members/revoke",
            IdOnly { id: member.0 },
            |this, r, cx| match r {
                Ok(_) => this.say(tr("Removed · re-encrypt its spaces on a computer"), cx),
                Err(e) => this.say(&e, cx),
            },
            cx,
        );
    }

    /// A member's requests approved: the spaces' keys wrapped to their new key (D-193).
    pub fn approve(&mut self, i: usize, member: MemberId, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(o) = s.orgs.get(i) else { return };
        let mut wraps = vec![];
        for p in requests(s, o).into_iter().filter(|p| p.member == member) {
            if let Some(k) = s.vault.space_key(p.space)
                && let Ok(w) = seamline_crypto::wrap_key(
                    &seamline_crypto::PublicKey(p.account_public),
                    k,
                    p.space.0.as_bytes(),
                )
            {
                wraps.push(Wrap {
                    space: p.space,
                    member: p.member,
                    wrapped: w,
                    key: Some(p.account_public.to_vec()),
                });
            }
        }
        if wraps.is_empty() {
            return;
        }
        self.org_call::<_, PushReply>(
            i,
            "/v1/grants",
            Grants { wraps },
            move |this, r, cx| match r {
                Ok(_) => {
                    if let Some(st) = this
                        .session()
                        .and_then(|s| s.orgs.get_mut(i))
                        .and_then(|o| o.state.as_mut())
                    {
                        st.pending.retain(|p| p.member != member);
                    }
                    this.say(tr("Approved"), cx);
                    this.org_sync(i, cx);
                }
                Err(e) => this.say(&e, cx),
            },
            cx,
        );
    }

    /// The activity asked of the server (newest first).
    pub fn load_activity(&mut self, i: usize, cx: &mut Context<Self>) {
        self.org_call::<_, LogPage>(
            i,
            "/v1/log/query",
            LogQuery {
                limit: 60,
                ..Default::default()
            },
            move |this, r, cx| {
                if let Some(s) = this.session() {
                    match r {
                        Ok(p) => s.activity = Some((i, p.events)),
                        Err(e) => s.toast = Some(e.into()),
                    }
                }
                cx.notify();
            },
            cx,
        );
    }

    /// An item copied into a space a member opens (78h "Share"): a new item there.
    pub fn share_to(&mut self, id: EntryId, space: SpaceId, who: String, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(mut e) = s.entries.iter().find(|e| e.id == id).cloned() else {
            return;
        };
        e.id = EntryId::new();
        e.space = space;
        e.favorite = false;
        e.touch(None);
        s.sheet = None;
        s.share_with = None;
        self.save_entry(e, Some(&format!("Shared with {who}")), cx);
    }
}

fn go(
    i: usize,
    p: AdminPage,
    cx: &mut Context<MobileApp>,
) -> impl Fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static {
    cx.listener(move |this, _, _, cx| {
        this.set(cx, |s| s.page = Some(crate::settings::Page::Admin(i, p)));
        if p == AdminPage::Activity {
            this.load_activity(i, cx);
        }
    })
}

/// The admin's rows on the organization's page (78h "Admin on a phone").
pub fn admin_rows(s: &Session, i: usize, t: &Tokens, cx: &mut Context<MobileApp>) -> Option<Div> {
    let o = s.orgs.get(i)?;
    let st = o.state.as_ref()?;
    if !can(o, Perm::Manage) && !can(o, Perm::Audit) {
        return None;
    }
    let n_req = requests(s, o)
        .iter()
        .map(|p| p.member)
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    let mut g = ui::group(t);
    if can(o, Perm::Manage) {
        g = g
            .child(
                ui::line(
                    "m-admin-members",
                    "users",
                    tr("Members"),
                    Some(st.members.iter().filter(|m| !m.revoked).count().to_string()),
                    true,
                    t,
                )
                .on_click(go(i, AdminPage::Members, cx))
                .test_support(),
            )
            .child(
                ui::line(
                    "m-admin-spaces",
                    "folder",
                    tr("Spaces"),
                    Some(st.spaces.len().to_string()),
                    true,
                    t,
                )
                .on_click(go(i, AdminPage::Spaces, cx))
                .test_support(),
            );
    }
    if can(o, Perm::Audit) {
        g = g.child(
            ui::line("m-admin-activity", "clock", tr("Activity"), None, true, t)
                .on_click(go(i, AdminPage::Activity, cx))
                .test_support(),
        );
    }
    if can(o, Perm::Manage) {
        g = g.child(
            ui::line(
                "m-admin-requests",
                "bell",
                tr("Requests"),
                (n_req > 0).then(|| n_req.to_string()),
                true,
                t,
            )
            .border_b_0()
            .on_click(go(i, AdminPage::Requests, cx))
            .test_support(),
        );
    }
    Some(
        div()
            .flex()
            .flex_col()
            .child(g)
            .child(ui::section(tr("On the computer"), t))
            .child(
                div()
                    .mx(px(14.))
                    .mt(px(4.))
                    .px(px(14.))
                    .py(px(10.))
                    .rounded(RADIUS)
                    .bg(t.surface)
                    .text_size(TEXT_SM)
                    .text_color(t.faint)
                    .child(tr("Security policy, encryption, server, backups; re-encrypting a space after a member leaves.")),
            ),
    )
}

/// Members, Spaces, Activity, Requests.
pub fn admin_screen(
    s: &Session,
    i: usize,
    p: AdminPage,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> Div {
    let Some(o) = s.orgs.get(i) else { return div() };
    let Some(st) = o.state.as_ref() else {
        return div();
    };
    let title = match p {
        AdminPage::Members => tr("Members"),
        AdminPage::Spaces => tr("Spaces"),
        AdminPage::Activity => tr("Activity"),
        AdminPage::Requests => tr("Requests"),
    };
    let mut list = div()
        .id("m-admin-list")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .pb(px(14.));
    let name_of = |m: MemberId| {
        st.members
            .iter()
            .find(|x| x.id == m)
            .map_or_else(|| "Someone".to_owned(), |x| x.name.clone())
    };
    match p {
        AdminPage::Members => {
            for m in st.members.iter().filter(|m| !m.revoked) {
                let id = m.id;
                let me = id == st.me.id;
                list = list.child(
                    div()
                        .id(SharedString::from(format!("m-member-{id}")))
                        .px(px(16.))
                        .py(px(9.))
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .border_b_1()
                        .border_color(t.line)
                        .cursor_pointer()
                        .child(crate::item::avatar(&m.name, 34., t))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(div().truncate().child(if me {
                                    crate::trf!("{} (you)", m.name)
                                } else {
                                    m.name.clone()
                                }))
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(TEXT_SM)
                                        .text_color(t.faint)
                                        .child(format!(
                                            "{} · {}",
                                            role_label(st, &m.role),
                                            m.email
                                        )),
                                ),
                        )
                        .when(!me, |d| {
                            d.on_click(cx.listener(move |this, _, _, cx| {
                                this.set(cx, |s| s.sheet = Some(Sheet::Member(i, id)))
                            }))
                        })
                        .test_support(),
                );
            }
        }
        AdminPage::Spaces => {
            for sv in &st.spaces {
                let name = o
                    .names
                    .get(&sv.id)
                    .cloned()
                    .unwrap_or_else(|| tr("A space you do not open").into());
                list = list.child(
                    div()
                        .id(SharedString::from(format!("m-aspace-{}", sv.id)))
                        .px(px(16.))
                        .py(px(10.))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .border_b_1()
                        .border_color(t.line)
                        .child(icon("folder", 15., t.muted))
                        .child(div().flex_1().truncate().child(name))
                        .when(sv.reserved, |d| d.child(icon("lock", 12., t.faint)))
                        .child(div().text_size(TEXT_SM).text_color(t.faint).child(format!(
                            "{} · {}",
                            crate::i18n::plural(sv.members.len(), "member", "members"),
                            crate::i18n::plural(sv.items as usize, "item", "items")
                        )))
                        .test_support(),
                );
            }
        }
        AdminPage::Activity => {
            let events = s
                .activity
                .as_ref()
                .filter(|(x, _)| *x == i)
                .map(|(_, e)| e.as_slice())
                .unwrap_or(&[]);
            if events.is_empty() {
                list = list.child(
                    div()
                        .px(px(18.))
                        .py(px(12.))
                        .text_color(t.faint)
                        .child(tr("Nothing yet")),
                );
            }
            for (n, e) in events.iter().enumerate() {
                let who = e.member.map_or_else(|| "The server".to_owned(), name_of);
                let what = match (&e.space, e.note.is_empty()) {
                    (_, false) => format!("{} · {}", tr(e.action.label()), e.note),
                    (Some(sp), true) => format!(
                        "{} · {}",
                        tr(e.action.label()),
                        o.names.get(sp).cloned().unwrap_or_default()
                    ),
                    (None, true) => tr(e.action.label()).to_owned(),
                };
                list = list.child(
                    div()
                        .id(SharedString::from(format!("m-event-{n}")))
                        .px(px(16.))
                        .py(px(8.))
                        .flex()
                        .flex_col()
                        .border_b_1()
                        .border_color(t.line)
                        .child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .flex_1()
                                        .truncate()
                                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                                        .child(who),
                                )
                                .child(
                                    div()
                                        .text_size(TEXT_SM)
                                        .text_color(t.faint)
                                        .child(when(e.at)),
                                ),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(TEXT_SM)
                                .text_color(t.muted)
                                .child(what),
                        )
                        .test_support(),
                );
            }
        }
        AdminPage::Requests => {
            let reqs = requests(s, o);
            let mut who: Vec<MemberId> = reqs.iter().map(|p| p.member).collect();
            who.dedup();
            if who.is_empty() {
                list = list.child(
                    div()
                        .px(px(18.))
                        .py(px(12.))
                        .text_color(t.faint)
                        .child(tr("No request")),
                );
            }
            for m in who {
                let spaces: Vec<String> = reqs
                    .iter()
                    .filter(|p| p.member == m)
                    .map(|p| o.names.get(&p.space).cloned().unwrap_or_default())
                    .collect();
                let device = st
                    .members
                    .iter()
                    .find(|x| x.id == m)
                    .map(|x| x.last_device.clone())
                    .unwrap_or_default();
                list = list.child(
                    div()
                        .mx(px(14.))
                        .mt(px(12.))
                        .px(px(14.))
                        .py(px(12.))
                        .rounded(RADIUS)
                        .bg(t.surface)
                        .border_1()
                        .border_color(t.line)
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .child(name_of(m)),
                        )
                        .when(!device.is_empty(), |d| {
                            d.child(div().text_size(TEXT_SM).text_color(t.faint).child(device))
                        })
                        .child(
                            div()
                                .text_size(TEXT_SM)
                                .text_color(t.muted)
                                .child(crate::trf!("Spaces it will open: {}", spaces.join(", "))),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("m-approve-{m}")))
                                .mt(px(4.))
                                .h(px(40.))
                                .rounded(px(10.))
                                .bg(t.accent)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_color(gpui_kit::white())
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .cursor_pointer()
                                .child(tr("Approve"))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.approve_checked(i, m, window, cx)
                                }))
                                .test_support(),
                        ),
                );
            }
        }
    }
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(ui::back(
            "m-admin-back",
            &o.m.name,
            t,
            cx,
            move |this, cx| this.set(cx, |s| s.page = Some(crate::settings::Page::Org(i))),
        ))
        .child(ui::title(title, t))
        .child(list)
}

/// A member tapped: remove them (Manage).
pub fn member_sheet(
    s: &Session,
    i: usize,
    m: MemberId,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> Div {
    let name = s
        .orgs
        .get(i)
        .and_then(|o| o.state.as_ref())
        .and_then(|st| st.members.iter().find(|x| x.id == m))
        .map_or_else(String::new, |x| x.name.clone());
    div()
        .flex()
        .flex_col()
        .child(sheet_title(&name, t))
        .child(
            div()
                .px(px(22.))
                .pb(px(14.))
                .text_size(TEXT_SM)
                .text_color(t.muted)
                .child(tr("They lose the organization's spaces at once; re-encrypt them on a computer after.")),
        )
        .child(
            ui::wide("m-member-remove", tr("Remove from the organization"), true, t)
                .bg(t.danger)
                .text_color(t.bg)
                .on_click(cx.listener(move |this, _, _, cx| this.revoke_member(i, m, cx)))
                .test_support(),
        )
}

/// Share an item (78h "Share"): a member chosen, then a space they open where the copy goes.
pub fn share_sheet(s: &Session, id: EntryId, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let Some(e) = s.entries.iter().find(|e| e.id == id) else {
        return div();
    };
    let mut d = div()
        .flex()
        .flex_col()
        .child(sheet_title(&crate::trf!("Share {}", e.name), t));
    match s.share_with {
        None => {
            let mut any = false;
            for (i, o) in s.orgs.iter().enumerate() {
                let Some(st) = &o.state else { continue };
                for m in st.members.iter().filter(|m| !m.revoked && m.id != st.me.id) {
                    any = true;
                    let mid = m.id;
                    d = d.child(
                        sheet_line(format!("m-share-to-{mid}"), m.name.clone(), false, t)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.set(cx, |s| s.share_with = Some((i, mid)))
                            }))
                            .test_support(),
                    );
                }
            }
            if !any {
                d = d.child(
                    div()
                        .px(px(22.))
                        .pb(px(12.))
                        .text_color(t.faint)
                        .child(tr("No one to share with yet")),
                );
            }
        }
        Some((i, m)) => {
            let Some(o) = s.orgs.get(i) else { return d };
            let Some(st) = &o.state else { return d };
            let who = st
                .members
                .iter()
                .find(|x| x.id == m)
                .map_or_else(String::new, |x| x.name.clone());
            let spaces: Vec<(SpaceId, String)> = st
                .spaces
                .iter()
                .filter(|sv| {
                    sv.members.contains(&m)
                        && sv.members.contains(&st.me.id)
                        && !o.hidden.contains(&sv.id)
                })
                .filter(|sv| s.vault.space_key(sv.id).is_some())
                .map(|sv| (sv.id, o.names.get(&sv.id).cloned().unwrap_or_default()))
                .collect();
            d = d.child(
                div()
                    .px(px(22.))
                    .pb(px(6.))
                    .text_size(TEXT_SM)
                    .text_color(t.muted)
                    .child(format!("A copy in a space {who} opens")),
            );
            if spaces.is_empty() {
                d = d.child(
                    div()
                        .px(px(22.))
                        .pb(px(12.))
                        .text_color(t.faint)
                        .child(tr("No space you both open: share one from a computer")),
                );
            }
            for (sp, name) in spaces {
                let who = who.clone();
                d =
                    d.child(
                        sheet_line(format!("m-share-space-{sp}"), name, false, t)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.share_to(id, sp, who.clone(), cx)
                            }))
                            .test_support(),
                    );
            }
        }
    }
    d
}
