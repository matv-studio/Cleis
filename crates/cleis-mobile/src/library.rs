//! The Library on a phone (mockups 78d, 78i): the tree as folders (favorites, then each space's
//! top pages and tables, Private last); a page read and written block by block, a bar above the
//! keyboard (add, bold, list, to-do, heading, delete), "+" opening the blocks in groups; a
//! table as cards (its columns do not fit), or as a board by its status, or through one of its
//! own views, its filters from the thin button; a row opened as its page (its fields one under
//! the other, its text, its tasks). Pages are the computer's Loro documents (D-151): every
//! change goes through `MobileApp::lib_change` (author, date, saved, synced), and a copy a sync
//! set aside is merged, never replaced (`take_merges`).

use crate::app::{MobileApp, Session, Sheet, icon, round_button, sheet_line, sheet_title};
use crate::i18n::tr;
use crate::theme::*;
use crate::ui;
use cleis_core::inline::{Mark, Rich};
use cleis_core::library::{
    self, Block, BlockKind, Cell, Field, FieldKind, Meta, NodeKind, PageDoc, PageError, Place,
    View, ViewKind,
};
use cleis_core::{PageId, SpaceId};
use gpui_kit::component::Sizable;
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, Entity, FontWeight, HighlightStyle, SharedString, StyledText,
    Subscription, TestSupportExt, Window, div, px,
};
use std::collections::{BTreeMap, BTreeSet};

/// A page of the Library, read.
pub struct LibNode {
    pub space: SpaceId,
    pub doc: PageDoc,
    pub meta: Meta,
}

/// How a table is shown (78i: Cards, Board, or one of its own views).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TableShow {
    #[default]
    Cards,
    Board,
    /// One of the table's views (its filters and sort), as cards.
    View(String),
}

/// A block being written.
pub struct Editing {
    pub page: PageId,
    pub block: String,
    pub input: Entity<TextareaState>,
    pub rich: Rich,
    pub _subs: Vec<Subscription>,
}

/// The Library tab's state.
#[derive(Default)]
pub struct LibUi {
    pub loaded: bool,
    pub nodes: BTreeMap<PageId, LibNode>,
    /// The pages opened, the one shown last.
    pub path: Vec<PageId>,
    pub editing: Option<Editing>,
    /// A page's title being written.
    pub title: Option<(PageId, Entity<InputState>)>,
    pub search: Option<Entity<InputState>>,
    pub show: BTreeMap<PageId, TableShow>,
    /// Options of a table's status left out (Filters), by table.
    pub hidden: BTreeMap<PageId, BTreeSet<String>>,
    /// Toggles unfolded on this phone.
    pub unfolded: BTreeSet<String>,
    /// The group of blocks shown by the "+" sheet (Basic, Media, Tables, Links).
    pub insert_tab: usize,
    /// A picture of the page open over it (D-295): its name and image.
    pub picture: Option<(String, std::sync::Arc<gpui_kit::RenderImage>)>,
}

impl LibUi {
    pub fn shown(&self) -> Option<PageId> {
        self.path.last().copied()
    }
}

/// Reads every page this vault can open, and merges what a sync set aside.
pub fn load(s: &mut Session) {
    let mut nodes = BTreeMap::new();
    for (id, space, bytes) in s.vault.pages().unwrap_or_default() {
        if let Ok(doc) = PageDoc::from_bytes(id, &bytes) {
            let meta = doc.meta_info();
            nodes.insert(id, LibNode { space, doc, meta });
        }
    }
    s.lib.nodes = nodes;
    s.lib.path.retain(|id| s.lib.nodes.contains_key(id));
    take_merges(s);
    s.lib.loaded = true;
}

/// The copies of pages a sync set aside, merged into the pages (D-151: never replaced).
pub fn take_merges(s: &mut Session) {
    for (id, space, bytes) in s.vault.take_merges().unwrap_or_default() {
        match s.lib.nodes.get_mut(&id) {
            Some(n) => {
                if let Ok((changed, _)) = n.doc.merge(&bytes)
                    && changed
                {
                    n.meta = n.doc.meta_info();
                    let _ = s
                        .vault
                        .put_page(id, n.space, cleis_core::now(), &n.doc.to_bytes());
                }
            }
            None => {
                if let Ok(doc) = PageDoc::from_bytes(id, &bytes) {
                    let meta = doc.meta_info();
                    let _ = s
                        .vault
                        .put_page(id, space, cleis_core::now(), &doc.to_bytes());
                    s.lib.nodes.insert(id, LibNode { space, doc, meta });
                }
            }
        }
    }
}

/// The pages under `parent` (the top ones of `space` when `None`), in their order; the
/// trash, templates and files left out (a file lives in its page).
pub fn children(s: &Session, parent: Option<PageId>, space: Option<SpaceId>) -> Vec<PageId> {
    let mut v: Vec<(&PageId, &LibNode)> = s
        .lib
        .nodes
        .iter()
        .filter(|(_, n)| n.meta.trashed.is_none() && !n.meta.template)
        .filter(|(_, n)| n.meta.kind != NodeKind::File)
        .filter(|(_, n)| match parent {
            Some(p) => n.meta.parent == Some(p),
            None => {
                space.is_none_or(|sp| n.space == sp)
                    && n.meta.parent.is_none_or(|p| !s.lib.nodes.contains_key(&p))
            }
        })
        .collect();
    v.sort_by(|a, b| {
        a.1.meta
            .order
            .partial_cmp(&b.1.meta.order)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.1.meta.title.cmp(&b.1.meta.title))
    });
    v.into_iter().map(|(id, _)| *id).collect()
}

fn title_of(n: &LibNode) -> String {
    if n.meta.title.trim().is_empty() {
        "Untitled".to_owned()
    } else {
        n.meta.title.clone()
    }
}

fn node_icon(n: &LibNode) -> &'static str {
    match n.meta.kind {
        NodeKind::Table => "table",
        NodeKind::Folder => "folder",
        NodeKind::File => "file",
        NodeKind::Page => "note",
    }
}

/// The emoji of a page (`emoji:📘`), if it has one.
fn emoji(n: &LibNode) -> Option<String> {
    n.meta
        .icon
        .as_deref()
        .and_then(|i| i.strip_prefix("emoji:"))
        .map(str::to_owned)
}

/// The pages a search finds by their title (the Vault's search too, 78a).
pub fn found(s: &Session, query: &str) -> Vec<PageId> {
    let q = cleis_core::text::fold(query.trim());
    if q.is_empty() {
        return vec![];
    }
    s.lib
        .nodes
        .iter()
        .filter(|(_, n)| n.meta.trashed.is_none() && !n.meta.template)
        .filter(|(_, n)| cleis_core::text::fold(&n.meta.title).contains(&q))
        .map(|(id, _)| *id)
        .collect()
}

impl MobileApp {
    fn lib(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut LibUi)) {
        self.set(cx, |s| f(&mut s.lib));
    }

    /// A change to a page (D-151): written in its document, its author and date kept, saved in
    /// the vault, synced after.
    pub fn lib_change<T>(
        &mut self,
        id: PageId,
        f: impl FnOnce(&PageDoc) -> Result<T, PageError>,
        cx: &mut Context<Self>,
    ) -> Option<T> {
        let s = self.session()?;
        let space = s.lib.nodes.get(&id)?.space;
        let me = crate::item::org_of(s, space).and_then(|_| {
            s.orgs
                .iter()
                .find(|o| {
                    s.vault
                        .org_spaces(&o.m.key())
                        .unwrap_or_default()
                        .iter()
                        .any(|(sp, _)| *sp == space)
                })
                .map(|o| o.m.member)
        });
        let n = s.lib.nodes.get_mut(&id)?;
        let out = f(&n.doc).ok();
        n.doc.touch(me);
        n.meta = n.doc.meta_info();
        let bytes = n.doc.to_bytes();
        let ok = s
            .vault
            .put_page(id, space, cleis_core::now(), &bytes)
            .is_ok();
        s.dirty = true;
        if !ok {
            s.toast = Some(tr("Not saved").into());
        }
        cx.notify();
        out
    }

    /// A page opened (a folder, a table, a page), over the one shown.
    pub fn lib_open(&mut self, id: PageId, cx: &mut Context<Self>) {
        self.commit_block(cx);
        self.lib(cx, |l| {
            l.path.push(id);
            l.title = None;
        });
    }

    /// Back to the page under the one shown (or the tree).
    pub fn lib_back(&mut self, cx: &mut Context<Self>) {
        self.commit_block(cx);
        self.commit_title(cx);
        self.lib(cx, |l| {
            l.path.pop();
        });
    }

    /// A new page (or a new row in a table, a page in a folder), opened with its title to
    /// write. At the top it goes to the person's own space.
    pub fn lib_new(&mut self, parent: Option<PageId>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let id = PageId::new();
        let (space, doc) = match parent.and_then(|p| s.lib.nodes.get(&p)) {
            Some(p) if p.meta.kind == NodeKind::Table => {
                (p.space, cleis_core::templates::new_row(&p.doc, id, ""))
            }
            Some(p) => (p.space, PageDoc::new(id, NodeKind::Page, "", parent)),
            None => (
                s.spaces
                    .iter()
                    .find(|(sp, _)| crate::item::org_of(s, *sp).is_none())
                    .map_or_else(|| s.vault.home_space(), |(sp, _)| *sp),
                PageDoc::new(id, NodeKind::Page, "", None),
            ),
        };
        let last = children(s, parent, parent.is_none().then_some(space))
            .last()
            .and_then(|x| s.lib.nodes.get(x))
            .map(|n| n.meta.order);
        let _ = doc.set_order(library::order_between(last, None));
        let meta = doc.meta_info();
        let _ = s
            .vault
            .put_page(id, space, cleis_core::now(), &doc.to_bytes());
        s.lib.nodes.insert(id, LibNode { space, doc, meta });
        s.dirty = true;
        s.lib.path.push(id);
        self.edit_title(id, window, cx);
    }

    /// The page's title in a box.
    pub fn edit_title(&mut self, id: PageId, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_block(cx);
        let text = self
            .session()
            .and_then(|s| s.lib.nodes.get(&id))
            .map(|n| n.meta.title.clone())
            .unwrap_or_default();
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Untitled")));
        let sub = cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                this.commit_title(cx);
            }
        });
        self._subs.push(sub);
        input.update(cx, |i, cx| {
            i.set_value(text, window, cx);
            i.focus(window, cx);
        });
        self.lib(cx, |l| l.title = Some((id, input)));
    }

    pub fn commit_title(&mut self, cx: &mut Context<Self>) {
        let Some((id, input)) = self.session().and_then(|s| s.lib.title.take()) else {
            return;
        };
        let text = input.read(cx).value().trim().to_owned();
        let before = self
            .session()
            .and_then(|s| s.lib.nodes.get(&id))
            .map(|n| n.meta.title.clone());
        if before.as_deref() != Some(text.as_str()) {
            self.lib_change(id, |d| d.set_title(&text), cx);
        }
        cx.notify();
    }

    /// A block tapped: written in a box (its styles kept, `inline::Rich`).
    pub fn edit_block(
        &mut self,
        page: PageId,
        block: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.commit_block(cx);
        self.commit_title(cx);
        let Some(b) = self
            .session()
            .and_then(|s| s.lib.nodes.get(&page))
            .and_then(|n| n.doc.block(block))
        else {
            return;
        };
        let code = b.kind == BlockKind::Code;
        let rich = if code {
            Rich::plain(&b.text)
        } else {
            Rich::from_source(&b.text)
        };
        let text = rich.text();
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 400)
                .submit_on_enter(!code)
                .placeholder(tr("Write, or + for a block"))
        });
        let at = text.len();
        input.update(cx, |i, cx| {
            i.set_value(text, window, cx);
            i.set_selected_range(at..at, cx);
            i.focus(window, cx);
        });
        let sub = cx.subscribe_in(
            &input,
            window,
            move |this, input, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => {
                    let (v, cur) = {
                        let st = input.read(cx);
                        (st.value().to_string(), st.cursor())
                    };
                    if let Some(e) = this.session().and_then(|s| s.lib.editing.as_mut()) {
                        e.rich.follow(&v, cur, None);
                    }
                }
                InputEvent::PressEnter { secondary, .. } if !*secondary => {
                    this.block_enter(window, cx);
                }
                _ => {}
            },
        );
        if let Some(s) = self.session() {
            s.lib.editing = Some(Editing {
                page,
                block: block.to_owned(),
                input,
                rich,
                _subs: vec![sub],
            });
        }
        cx.notify();
    }

    /// The block written kept in its page.
    pub fn commit_block(&mut self, cx: &mut Context<Self>) {
        let Some(e) = self.session().and_then(|s| s.lib.editing.take()) else {
            return;
        };
        let src = e.rich.to_source();
        let before = self
            .session()
            .and_then(|s| s.lib.nodes.get(&e.page))
            .and_then(|n| n.doc.block(&e.block))
            .map(|b| b.text);
        if before.as_deref() != Some(src.as_str()) {
            self.lib_change(e.page, |d| d.set_text(&e.block, &src), cx);
        }
        cx.notify();
    }

    /// Enter: the block kept, a new one after it (a list goes on; an empty list line becomes
    /// text, as in Notion).
    pub fn block_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((page, block, empty)) = self.session().and_then(|s| {
            s.lib
                .editing
                .as_ref()
                .map(|e| (e.page, e.block.clone(), e.rich.text().trim().is_empty()))
        }) else {
            return;
        };
        let kind = self
            .session()
            .and_then(|s| s.lib.nodes.get(&page))
            .and_then(|n| n.doc.block(&block))
            .map(|b| b.kind)
            .unwrap_or(BlockKind::Text);
        if empty && kind.is_list() {
            self.commit_block(cx);
            self.lib_change(page, |d| d.set_kind(&block, BlockKind::Text), cx);
            self.edit_block(page, &block, window, cx);
            return;
        }
        self.commit_block(cx);
        let next = if kind.continues() {
            kind
        } else {
            BlockKind::Text
        };
        let b = Block::new(next, "");
        if let Some(id) = self.lib_change(page, |d| d.insert(Place::After(block.clone()), &b), cx) {
            self.edit_block(page, &id, window, cx);
        }
    }

    /// A block added from "+" (78i), after the one written (or at the end), and written.
    pub fn insert_block(&mut self, kind: BlockKind, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.session().and_then(|s| s.lib.shown()) else {
            return;
        };
        let after = self
            .session()
            .and_then(|s| s.lib.editing.as_ref().map(|e| e.block.clone()));
        self.commit_block(cx);
        let b = match kind {
            BlockKind::Grid => PageDoc::new_grid(3, 3),
            k => Block::new(k, ""),
        };
        let place = after.map_or(Place::End, Place::After);
        let id = self.lib_change(page, |d| d.insert(place, &b), cx);
        if let Some(s) = self.session() {
            s.sheet = None;
        }
        if let Some(id) = id
            && kind.has_text()
        {
            self.edit_block(page, &id, window, cx);
        }
        cx.notify();
    }

    /// A link to a page added from "+" › Links.
    pub fn insert_link(&mut self, to: PageId, cx: &mut Context<Self>) {
        let Some(page) = self.session().and_then(|s| s.lib.shown()) else {
            return;
        };
        let after = self
            .session()
            .and_then(|s| s.lib.editing.as_ref().map(|e| e.block.clone()));
        self.commit_block(cx);
        let mut b = Block::new(BlockKind::Link, "");
        b.target = Some(format!("page:{to}"));
        self.lib_change(
            page,
            |d| d.insert(after.map_or(Place::End, Place::After), &b),
            cx,
        );
        self.set(cx, |s| s.sheet = None);
    }

    /// The bar's buttons: the block written turned into a list, a to-do, a heading (or back to
    /// text); bold on the words chosen; the block taken away.
    pub fn block_kind(&mut self, kind: BlockKind, window: &mut Window, cx: &mut Context<Self>) {
        let Some((page, block)) = self
            .session()
            .and_then(|s| s.lib.editing.as_ref().map(|e| (e.page, e.block.clone())))
        else {
            return;
        };
        let now = self
            .session()
            .and_then(|s| s.lib.nodes.get(&page))
            .and_then(|n| n.doc.block(&block))
            .map(|b| b.kind);
        let to = if now == Some(kind) {
            BlockKind::Text
        } else {
            kind
        };
        self.commit_block(cx);
        self.lib_change(page, |d| d.set_kind(&block, to), cx);
        self.edit_block(page, &block, window, cx);
    }

    pub fn block_bold(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(e) = s.lib.editing.as_mut() else {
            return;
        };
        let r = e.input.read(cx).selected_range();
        if r.is_empty() {
            return;
        }
        e.rich.toggle(r.clone(), &Mark::Bold);
        let (page, block) = (e.page, e.block.clone());
        self.commit_block(cx);
        self.edit_block(page, &block, window, cx);
        if let Some(e) = self.session().and_then(|s| s.lib.editing.as_ref()) {
            let input = e.input.clone();
            input.update(cx, |i, cx| i.set_selected_range(r, cx));
        }
    }

    pub fn block_remove(&mut self, cx: &mut Context<Self>) {
        let Some(e) = self.session().and_then(|s| s.lib.editing.take()) else {
            return;
        };
        self.lib_change(e.page, |d| d.remove(&e.block), cx);
    }

    /// A to-do ticked (or a toggle folded) with a tap.
    pub fn block_check(&mut self, page: PageId, block: String, on: bool, cx: &mut Context<Self>) {
        self.lib_change(page, |d| d.set_checked(&block, on), cx);
    }

    /// A page made a favorite, or no longer (the Library's favorites, synced).
    pub fn lib_favorite(&mut self, id: PageId, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let key = id.to_string();
        let fav = &mut s.prefs.library.favorites;
        let on = if let Some(i) = fav.iter().position(|f| *f == key) {
            fav.remove(i);
            false
        } else {
            fav.push(key);
            true
        };
        let _ = s.vault.set_preferences(&mut s.prefs);
        s.dirty = true;
        s.sheet = None;
        self.say(
            if on {
                tr("Added to favorites")
            } else {
                tr("Removed from favorites")
            },
            cx,
        );
    }

    /// A page to the trash (with what is under it, as on the computer).
    pub fn lib_trash(&mut self, id: PageId, cx: &mut Context<Self>) {
        let now = cleis_core::now();
        self.lib_change(id, |d| d.set_trashed(Some(now)), cx);
        self.set(cx, |s| {
            s.lib.path.retain(|p| *p != id);
            s.sheet = None;
        });
        self.say(tr("Moved to trash"), cx);
    }

    /// Swipe › Trash (78n): a page with pages under it is asked first.
    pub fn lib_trash_asked(&mut self, id: PageId, cx: &mut Context<Self>) {
        let has_kids = self
            .session()
            .is_some_and(|s| !children(s, Some(id), None).is_empty());
        if has_kids {
            self.set(cx, |s| s.sheet = Some(Sheet::LibTrash(id)));
        } else {
            self.lib_trash(id, cx);
        }
    }
}

// ---------- the tree ----------

fn node_row(
    s: &Session,
    id: PageId,
    t: &Tokens,
    width: f32,
    cx: &mut Context<MobileApp>,
) -> AnyElement {
    let Some(n) = s.lib.nodes.get(&id) else {
        return div().into_any_element();
    };
    let kids = children(s, Some(id), None).len();
    let front = div()
        .id(SharedString::from(format!("m-lib-{id}")))
        .px(px(16.))
        .flex()
        .items_center()
        .gap(px(12.))
        .child(match emoji(n) {
            Some(e) => div().w(px(18.)).text_center().child(e).into_any_element(),
            None => icon(node_icon(n), 16., t.muted).into_any_element(),
        })
        .child(div().flex_1().min_w_0().truncate().child(title_of(n)))
        .when(kids > 0, |d| {
            d.child(
                div()
                    .text_size(TEXT_SM)
                    .text_color(t.faint)
                    .child(kids.to_string()),
            )
        })
        .child(icon("chevronR", 13., t.faint));
    crate::swipe::row(s, crate::swipe::RowId::Page(id), front, width, t, cx).into_any_element()
}

/// The Library (78i "Library home"): favorites, each space's top pages, Private last.
pub fn home_screen(s: &Session, t: &Tokens, width: f32, cx: &mut Context<MobileApp>) -> Div {
    let query = s
        .lib
        .search
        .as_ref()
        .map(|i| i.read(cx).value().to_string())
        .unwrap_or_default();
    let mut list = div()
        .id("m-lib-tree")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .pb(px(16.));
    if !query.trim().is_empty() {
        let hits = found(s, &query);
        list = list.child(ui::section(tr("Pages"), t));
        if hits.is_empty() {
            list = list.child(
                div()
                    .px(px(18.))
                    .py(px(10.))
                    .text_color(t.faint)
                    .child(tr("No page")),
            );
        }
        for id in hits {
            list = list.child(node_row(s, id, t, width, cx));
        }
    } else {
        let favs: Vec<PageId> = s
            .prefs
            .library
            .favorites
            .iter()
            .filter_map(|f| f.parse().ok().map(PageId))
            .filter(|id| {
                s.lib
                    .nodes
                    .get(id)
                    .is_some_and(|n| n.meta.trashed.is_none())
            })
            .collect();
        if !favs.is_empty() {
            list = list.child(ui::section(tr("Favorites"), t));
            for id in favs {
                list = list.child(node_row(s, id, t, width, cx));
            }
        }
        // The organizations' spaces first, the person's own last ("Private").
        let mut spaces: Vec<(SpaceId, String, bool)> = s
            .spaces
            .iter()
            .map(|(sp, name)| match crate::item::org_of(s, *sp) {
                Some(o) => (
                    *sp,
                    if name == o {
                        o.to_owned()
                    } else {
                        format!("{o} · {name}")
                    },
                    true,
                ),
                None => (*sp, tr("Private").to_owned(), false),
            })
            .collect();
        spaces.sort_by_key(|x| !x.2);
        let mut seen_private = false;
        for (sp, name, org) in spaces {
            let tops = children(s, None, Some(sp));
            if tops.is_empty() {
                continue;
            }
            if !org && seen_private {
                // Several spaces of one's own: one Private section.
            } else {
                list = list.child(ui::section(&name, t));
            }
            seen_private |= !org;
            for id in tops {
                list = list.child(node_row(s, id, t, width, cx));
            }
        }
        if s.lib.nodes.is_empty() {
            list = list.child(
                div()
                    .py(px(40.))
                    .flex()
                    .justify_center()
                    .text_color(t.faint)
                    .child(tr("No page yet")),
            );
        }
    }
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(
            div()
                .px(px(18.))
                .pt(px(14.))
                .pb(px(6.))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(TITLE)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr("Library")),
                )
                .child(
                    round_button("m-lib-new".into(), "plus", t)
                        .bg(t.surface)
                        .on_click(cx.listener(|this, _, window, cx| this.lib_new(None, window, cx)))
                        .test_support(),
                ),
        )
        .when_some(s.lib.search.as_ref(), |d, input| {
            d.child(
                div().px(px(14.)).pb(px(6.)).child(
                    Input::new(input)
                        .id("m-lib-search")
                        .prefix(icon("search", 15., t.faint)),
                ),
            )
        })
        .child(list)
}

/// A folder: its pages.
fn folder_screen(
    s: &Session,
    id: PageId,
    t: &Tokens,
    width: f32,
    cx: &mut Context<MobileApp>,
) -> Div {
    let n = &s.lib.nodes[&id];
    let mut list = div()
        .id("m-lib-folder")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .restrict_scroll_to_axis();
    for k in children(s, Some(id), None) {
        list = list.child(node_row(s, k, t, width, cx));
    }
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(back_bar(s, id, t, cx))
        .child(ui::title(&title_of(n), t))
        .child(list)
}

fn back_bar(
    s: &Session,
    id: PageId,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> gpui_kit::Stateful<Div> {
    let under = s
        .lib
        .path
        .iter()
        .rev()
        .nth(1)
        .and_then(|p| s.lib.nodes.get(p))
        .map_or("Library".to_owned(), title_of);
    let kind = s.lib.nodes.get(&id).map(|n| n.meta.kind);
    ui::back("m-lib-back", &under, t, cx, |this, cx| this.lib_back(cx))
        .when(kind != Some(NodeKind::Page), |d| {
            d.child(
                round_button("m-lib-add".into(), "plus", t)
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.lib_new(Some(id), window, cx)),
                    )
                    .test_support(),
            )
        })
        .child(
            round_button("m-lib-more".into(), "more", t)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set(cx, |s| {
                        s.sheet = Some(Sheet::Hold(crate::swipe::RowId::Page(id)))
                    })
                }))
                .test_support(),
        )
}

// ---------- tables ----------

/// A choice's colour by its tone (the charter's functional colours).
fn tone(t: &Tokens, tone: Option<&str>) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    let c = match tone {
        Some("ok") => gpui_kit::rgb(0x6fcf97),
        Some("warn") => gpui_kit::rgb(0xf3c969),
        Some("danger") => gpui_kit::rgb(0xff9b92),
        Some("set") => gpui_kit::rgb(0x7fb0ff),
        Some("auto") => gpui_kit::rgb(0x5fd0dc),
        _ => return (t.raised, t.text),
    };
    let c: gpui_kit::Hsla = c.into();
    (
        c.opacity(0.16),
        if t.light {
            c.opacity(1.).blend(gpui_kit::black().opacity(0.4))
        } else {
            c
        },
    )
}

/// A cell as the phone shows it: choices by label, people and contacts by name, dates.
fn cell_text(s: &Session, row: PageId, f: &Field, cells: &BTreeMap<String, Cell>) -> String {
    let c = cells.get(&f.id);
    match (&f.kind, c) {
        (FieldKind::Title, _) => s.lib.nodes.get(&row).map(title_of).unwrap_or_default(),
        (FieldKind::Tasks, _) => {
            let all: Vec<_> = s.tasks.iter().filter(|x| x.page == Some(row)).collect();
            if all.is_empty() {
                String::new()
            } else {
                format!(
                    "{} of {} done",
                    all.iter().filter(|x| x.done.is_some()).count(),
                    all.len()
                )
            }
        }
        (_, Some(Cell::People(ids))) => ids
            .iter()
            .filter_map(|m| {
                s.orgs
                    .iter()
                    .flat_map(|o| o.members.iter())
                    .find(|(x, _)| x == m)
                    .map(|(_, n)| n.clone())
            })
            .collect::<Vec<_>>()
            .join(", "),
        (_, Some(Cell::Contact(cid))) => s
            .contacts
            .iter()
            .find(|c| c.id == *cid)
            .map(|c| {
                if c.company.trim().is_empty() {
                    c.display_name()
                } else {
                    c.company.clone()
                }
            })
            .unwrap_or_default(),
        (_, Some(Cell::Date(d))) => crate::calendar::day_short(*d),
        (_, Some(Cell::Pages(ids))) => ids
            .iter()
            .filter_map(|p| s.lib.nodes.get(p).map(title_of))
            .collect::<Vec<_>>()
            .join(", "),
        (k, Some(c)) => c.display(k),
        (_, None) => String::new(),
    }
}

/// The table's status: its first choice field.
fn status_field(fields: &[Field]) -> Option<&Field> {
    fields
        .iter()
        .find(|f| f.id == "status" && matches!(f.kind, FieldKind::Choice { .. }))
        .or_else(|| {
            fields
                .iter()
                .find(|f| matches!(f.kind, FieldKind::Choice { .. }))
        })
}

/// The rows shown: the view's filters and sort, the options left out by Filters.
fn rows_shown(s: &Session, table: PageId) -> Vec<PageId> {
    let Some(n) = s.lib.nodes.get(&table) else {
        return vec![];
    };
    let fields = n.doc.fields();
    let mut rows = children(s, Some(table), None);
    let view: Option<View> = match s.lib.show.get(&table) {
        Some(TableShow::View(v)) => n.doc.views().into_iter().find(|x| &x.id == v),
        _ => None,
    };
    let today = s.today;
    if let Some(v) = &view {
        rows.retain(|r| {
            let cells = s
                .lib
                .nodes
                .get(r)
                .map(|x| x.doc.cells())
                .unwrap_or_default();
            v.filters.iter().all(|f| {
                fields
                    .iter()
                    .find(|x| x.id == f.field)
                    .is_none_or(|fd| f.matches_on(cells.get(&f.field), &fd.kind, today))
            })
        });
        if let Some((field, asc)) = &v.sort
            && let Some(fd) = fields.iter().find(|x| &x.id == field)
        {
            rows.sort_by(|a, b| {
                let ca = s.lib.nodes.get(a).and_then(|x| x.doc.cell(field));
                let cb = s.lib.nodes.get(b).and_then(|x| x.doc.cell(field));
                let o = match (ca, cb) {
                    (Some(x), Some(y)) => x.cmp_for(&y, &fd.kind),
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    (None, None) => std::cmp::Ordering::Equal,
                };
                if *asc { o } else { o.reverse() }
            });
        }
    }
    if let (Some(hidden), Some(st)) = (s.lib.hidden.get(&table), status_field(&fields)) {
        rows.retain(|r| {
            let v = s.lib.nodes.get(r).and_then(|x| x.doc.cell(&st.id));
            !matches!(v, Some(Cell::Choice(c)) if hidden.contains(&c))
        });
    }
    rows
}

fn chip(text: String, bg: gpui_kit::Hsla, fg: gpui_kit::Hsla) -> Div {
    div()
        .h(px(22.))
        .px(px(8.))
        .rounded(px(6.))
        .bg(bg)
        .flex()
        .items_center()
        .text_size(TEXT_SM)
        .text_color(fg)
        .child(text)
}

/// A row as a card (78i "A table"): its title and number, its choices as chips, its date and
/// people.
fn card(
    s: &Session,
    row: PageId,
    fields: &[Field],
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> AnyElement {
    let Some(n) = s.lib.nodes.get(&row) else {
        return div().into_any_element();
    };
    let cells = n.doc.cells();
    let number = library::number_in(fields, &cells);
    let mut chips = div().flex().flex_wrap().gap(px(6.));
    let mut chip_n = 0;
    let mut tail: Vec<String> = vec![];
    for f in fields {
        match (&f.kind, cells.get(&f.id)) {
            (FieldKind::Choice { options }, Some(Cell::Choice(c))) => {
                if let Some(o) = options.iter().find(|o| &o.id == c) {
                    let (bg, fg) = tone(t, o.tone.as_deref());
                    chips = chips.child(chip(o.label.clone(), bg, fg));
                    chip_n += 1;
                }
            }
            (FieldKind::Contact, Some(_)) | (FieldKind::Multi { .. }, Some(_)) => {
                let v = cell_text(s, row, f, &cells);
                if !v.is_empty() {
                    chips = chips.child(chip(v, t.raised, t.text));
                    chip_n += 1;
                }
            }
            (FieldKind::Date, Some(_)) => {
                tail.insert(0, format!("{} {}", f.name, cell_text(s, row, f, &cells)))
            }
            (FieldKind::People, Some(_)) => {
                let v = cell_text(s, row, f, &cells);
                if !v.is_empty() {
                    tail.push(v);
                }
            }
            _ => {}
        }
    }
    div()
        .id(SharedString::from(format!("m-card-{row}")))
        .mx(px(14.))
        .mt(px(10.))
        .px(px(14.))
        .py(px(12.))
        .rounded(RADIUS)
        .bg(t.surface)
        .border_1()
        .border_color(t.line)
        .flex()
        .flex_col()
        .gap(px(8.))
        .cursor_pointer()
        .active(|d| d.bg(t.hover))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title_of(n)),
                )
                .when(!number.is_empty(), |d| {
                    d.child(div().text_size(TEXT_SM).text_color(t.faint).child(number))
                }),
        )
        .when(chip_n > 0, |d| d.child(chips))
        .when(!tail.is_empty(), |d| {
            d.child(
                div()
                    .text_size(TEXT_SM)
                    .text_color(t.faint)
                    .child(tail.join(" · ")),
            )
        })
        .on_click(cx.listener(move |this, _, _, cx| this.lib_open(row, cx)))
        .test_support()
        .into_any_element()
}

/// A table (78i "A table"): cards, or a board by its status.
fn table_screen(s: &Session, id: PageId, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let n = &s.lib.nodes[&id];
    let fields = n.doc.fields();
    let rows = rows_shown(s, id);
    let total = children(s, Some(id), None).len();
    let where_ =
        crate::item::org_of(s, n.space).map_or_else(|| tr("Private").to_owned(), str::to_owned);
    let mut body = div()
        .id("m-lib-cards")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .pb(px(14.));
    if s.lib.show.get(&id) == Some(&TableShow::Board)
        && let Some(st) = status_field(&fields)
        && let FieldKind::Choice { options } = &st.kind
    {
        let mut cols = div()
            .id("m-lib-board")
            .flex()
            .gap(px(10.))
            .px(px(14.))
            .overflow_x_scroll();
        for o in options {
            let in_col: Vec<PageId> = rows
                .iter()
                .copied()
                .filter(|r| {
                    matches!(s.lib.nodes.get(r).and_then(|x| x.doc.cell(&st.id)), Some(Cell::Choice(c)) if c == o.id)
                })
                .collect();
            let (bg, fg) = tone(t, o.tone.as_deref());
            let mut col = div().w(px(260.)).flex_none().flex().flex_col().child(
                div()
                    .pt(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(chip(o.label.clone(), bg, fg))
                    .child(
                        div()
                            .text_size(TEXT_SM)
                            .text_color(t.faint)
                            .child(in_col.len().to_string()),
                    ),
            );
            for r in in_col {
                col = col.child(div().mx(px(-14.)).child(card(s, r, &fields, t, cx)));
            }
            cols = cols.child(col);
        }
        body = body.child(cols.test_support());
    } else {
        for r in &rows {
            body = body.child(card(s, *r, &fields, t, cx));
        }
        if rows.is_empty() {
            body = body.child(
                div()
                    .py(px(30.))
                    .flex()
                    .justify_center()
                    .text_color(t.faint)
                    .child(tr("No row")),
            );
        }
    }
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(back_bar(s, id, t, cx))
        .child(ui::title(&title_of(n), t).pb(px(2.)))
        .child(
            div()
                .id("m-lib-count")
                .px(px(18.))
                .text_size(TEXT_SM)
                .text_color(t.faint)
                .child(format!("{where_} · {} of {total} rows", rows.len()))
                .test_support(),
        )
        .child(body)
}

/// The thin left button of a table: how it is shown.
pub fn show_label(s: &Session, table: PageId) -> String {
    match s.lib.show.get(&table) {
        None | Some(TableShow::Cards) => tr("Cards").into(),
        Some(TableShow::Board) => tr("Board").into(),
        Some(TableShow::View(v)) => s
            .lib
            .nodes
            .get(&table)
            .and_then(|n| n.doc.views().into_iter().find(|x| &x.id == v))
            .map_or(tr("View").into(), |x| x.name),
    }
}

/// Cards, Board, the table's own views (78i).
pub fn show_sheet(s: &Session, table: PageId, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let cur = s.lib.show.get(&table).cloned().unwrap_or_default();
    let mut d = div().flex().flex_col().child(sheet_title(tr("Show as"), t));
    let mut opts = vec![
        ("cards".to_owned(), "Cards".to_owned(), TableShow::Cards),
        ("board".to_owned(), "Board".to_owned(), TableShow::Board),
    ];
    if let Some(n) = s.lib.nodes.get(&table) {
        for v in n
            .doc
            .views()
            .into_iter()
            .filter(|v| !v.off && v.kind != ViewKind::Board)
        {
            opts.push((
                format!("view-{}", v.id),
                v.name.clone(),
                TableShow::View(v.id.clone()),
            ));
        }
    }
    for (key, label, show) in opts {
        let on = cur == show;
        d = d.child(
            sheet_line(format!("m-show-{key}"), label, on, t)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let show = show.clone();
                    this.set(cx, |s| {
                        s.lib.show.insert(table, show);
                        s.sheet = None;
                    })
                }))
                .test_support(),
        );
    }
    d
}

/// The table's filters (78f): the options of its status shown or not.
pub fn filter_sheet(s: &Session, table: PageId, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let mut d = div().flex().flex_col().child(sheet_title(tr("Show"), t));
    let Some(n) = s.lib.nodes.get(&table) else {
        return d;
    };
    let fields = n.doc.fields();
    let Some(FieldKind::Choice { options }) = status_field(&fields).map(|f| f.kind.clone()) else {
        return d.child(
            div()
                .px(px(22.))
                .pb(px(10.))
                .text_color(t.faint)
                .child(tr("No filter for this table")),
        );
    };
    let hidden = s.lib.hidden.get(&table).cloned().unwrap_or_default();
    for o in options {
        let on = !hidden.contains(&o.id);
        let oid = o.id.clone();
        d = d.child(
            sheet_line(format!("m-libf-{}", o.id), o.label.clone(), on, t)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let oid = oid.clone();
                    this.set(cx, |s| {
                        let h = s.lib.hidden.entry(table).or_default();
                        if !h.remove(&oid) {
                            h.insert(oid);
                        }
                    })
                }))
                .test_support(),
        );
    }
    d
}

/// The count on the thin Filters button of a table.
pub fn filter_count(s: &Session, table: PageId) -> usize {
    s.lib.hidden.get(&table).map_or(0, BTreeSet::len)
}

// ---------- a page ----------

/// Text with its styles (bold, italic, struck, code, links).
fn styled(source: &str, t: &Tokens) -> StyledText {
    let rich = Rich::from_source(source);
    let text = rich.text();
    let mut hl = vec![];
    for r in rich.runs() {
        let st = r.style;
        let mut h = HighlightStyle::default();
        let mut any = false;
        if st.bold {
            h.font_weight = Some(FontWeight::SEMIBOLD);
            any = true;
        }
        if st.italic {
            h.font_style = Some(gpui_kit::FontStyle::Italic);
            any = true;
        }
        if st.strike {
            h.strikethrough = Some(gpui_kit::StrikethroughStyle {
                thickness: px(1.),
                color: None,
            });
            any = true;
        }
        if st.underline || r.link.is_some() {
            h.underline = Some(gpui_kit::UnderlineStyle {
                thickness: px(1.),
                color: None,
                wavy: false,
            });
            any = true;
        }
        if r.link.is_some() {
            h.color = Some(gpui_kit::rgb(LINK).into());
            any = true;
        }
        if st.code {
            h.background_color = Some(t.raised);
            any = true;
        }
        if any {
            hl.push((r.range, h));
        }
    }
    StyledText::new(text).with_highlights(hl)
}

fn block_view(
    s: &Session,
    page: PageId,
    b: &Block,
    depth: usize,
    number: usize,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> AnyElement {
    // The block written: its box.
    if let Some(e) = s
        .lib
        .editing
        .as_ref()
        .filter(|e| e.page == page && e.block == b.id)
    {
        let lead = match b.kind {
            BlockKind::Bullet => Some("•".to_owned()),
            BlockKind::Number => Some(format!("{number}.")),
            BlockKind::Task => Some("☐".to_owned()),
            _ => None,
        };
        let size = match b.heading() {
            Some(1) => px(22.),
            Some(2) => px(19.),
            Some(3) => TEXT_LG,
            _ => TEXT_MD,
        };
        return div()
            .id(SharedString::from(format!("m-block-{}", b.id)))
            .pl(px(18. + 18. * depth as f32))
            .pr(px(14.))
            .py(px(2.))
            .flex()
            .gap(px(6.))
            .text_size(size)
            .when_some(lead, |d, l| {
                d.child(div().pt(px(6.)).text_color(t.muted).child(l))
            })
            .child(
                div()
                    .id("m-block-box")
                    .flex_1()
                    .min_w_0()
                    .rounded(px(6.))
                    .bg(t.surface)
                    .child(Textarea::new(&e.input).appearance(false).large())
                    .test_support(),
            )
            .test_support()
            .into_any_element();
    }
    let bid = b.id.clone();
    let pad = 18. + 18. * depth as f32;
    let text_line = |el: StyledText, size: gpui_kit::Pixels, weight: FontWeight| {
        div()
            .id(SharedString::from(format!("m-block-{}", b.id)))
            .pl(px(pad))
            .pr(px(14.))
            .py(px(4.))
            .text_size(size)
            .font_weight(weight)
            .min_h(px(24.))
            .cursor_pointer()
            .child(el)
    };
    let el: AnyElement = match b.kind {
        BlockKind::H1 | BlockKind::H2 | BlockKind::H3 => {
            let size = match b.kind {
                BlockKind::H1 => px(22.),
                BlockKind::H2 => px(19.),
                _ => TEXT_LG,
            };
            text_line(styled(&b.text, t), size, FontWeight::SEMIBOLD)
                .pt(px(12.))
                .on_click(tap(page, bid.clone(), cx))
                .test_support()
                .into_any_element()
        }
        BlockKind::Bullet | BlockKind::Number => {
            let lead = if b.kind == BlockKind::Bullet {
                "•".to_owned()
            } else {
                format!("{number}.")
            };
            div()
                .id(SharedString::from(format!("m-block-{}", b.id)))
                .pl(px(pad))
                .pr(px(14.))
                .py(px(3.))
                .flex()
                .gap(px(8.))
                .cursor_pointer()
                .child(div().text_color(t.muted).child(lead))
                .child(div().flex_1().min_w_0().child(styled(&b.text, t)))
                .on_click(tap(page, bid.clone(), cx))
                .test_support()
                .into_any_element()
        }
        BlockKind::Task => {
            let on = b.checked;
            let check_id = b.id.clone();
            div()
                .id(SharedString::from(format!("m-block-{}", b.id)))
                .pl(px(pad))
                .pr(px(14.))
                .py(px(4.))
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    div()
                        .id(SharedString::from(format!("m-check-{}", b.id)))
                        .size(px(18.))
                        .flex_none()
                        .rounded(px(5.))
                        .border_1()
                        .border_color(if on { t.accent } else { t.line_strong })
                        .when(on, |d| d.bg(t.accent))
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(on, |d| d.child(icon("check", 12., gpui_kit::white())))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.block_check(page, check_id.clone(), !on, cx)
                        }))
                        .test_support(),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("m-task-text-{}", b.id)))
                        .flex_1()
                        .min_w_0()
                        .cursor_pointer()
                        .when(on, |d| d.text_color(t.faint).line_through())
                        .child(styled(&b.text, t))
                        .on_click(tap(page, bid.clone(), cx)),
                )
                .test_support()
                .into_any_element()
        }
        BlockKind::Toggle => {
            let open = s.lib.unfolded.contains(&b.id);
            let key = b.id.clone();
            let mut d = div().flex().flex_col().child(
                div()
                    .id(SharedString::from(format!("m-block-{}", b.id)))
                    .pl(px(pad))
                    .pr(px(14.))
                    .py(px(4.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .id(SharedString::from(format!("m-fold-{}", b.id)))
                            .cursor_pointer()
                            .child(icon(if open { "caretD" } else { "caretR" }, 13., t.muted))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let k = key.clone();
                                this.lib(cx, |l| {
                                    if !l.unfolded.remove(&k) {
                                        l.unfolded.insert(k);
                                    }
                                })
                            }))
                            .test_support(),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("m-toggle-text-{}", b.id)))
                            .flex_1()
                            .cursor_pointer()
                            .when(b.heading().is_some(), |d| {
                                d.font_weight(FontWeight::SEMIBOLD)
                            })
                            .child(styled(&b.text, t))
                            .on_click(tap(page, bid.clone(), cx)),
                    )
                    .test_support(),
            );
            if open {
                d = d.child(blocks_view(s, page, &b.children, depth + 1, t, cx));
            }
            d.into_any_element()
        }
        BlockKind::Quote => div()
            .id(SharedString::from(format!("m-block-{}", b.id)))
            .ml(px(pad))
            .mr(px(14.))
            .my(px(4.))
            .pl(px(12.))
            .border_l_2()
            .border_color(t.line_strong)
            .child(framed(s, page, b, t, cx).text_color(t.muted))
            .test_support()
            .into_any_element(),
        BlockKind::Callout => div()
            .id(SharedString::from(format!("m-block-{}", b.id)))
            .ml(px(pad))
            .mr(px(14.))
            .my(px(6.))
            .px(px(12.))
            .py(px(10.))
            .rounded(RADIUS)
            .bg(t.surface)
            .flex()
            .gap(px(8.))
            .child(div().child(b.icon.clone().unwrap_or_else(|| "💡".into())))
            .child(framed(s, page, b, t, cx).flex_1().min_w_0())
            .test_support()
            .into_any_element(),
        BlockKind::Code => div()
            .id(SharedString::from(format!("m-block-{}", b.id)))
            .ml(px(pad))
            .mr(px(14.))
            .my(px(6.))
            .px(px(12.))
            .py(px(10.))
            .rounded(px(8.))
            .bg(t.surface)
            .font_family("Geist Mono")
            .text_size(TEXT_SM)
            .cursor_pointer()
            .child(b.text.clone())
            .on_click(tap(page, bid.clone(), cx))
            .test_support()
            .into_any_element(),
        BlockKind::Divider => div()
            .mx(px(pad))
            .my(px(10.))
            .h(px(1.))
            .bg(t.line_strong)
            .into_any_element(),
        BlockKind::Link => {
            let target = b
                .target
                .as_deref()
                .and_then(|x| x.strip_prefix("page:"))
                .and_then(|x| x.parse().ok())
                .map(PageId);
            let name = target
                .and_then(|p| s.lib.nodes.get(&p))
                .map_or("Missing page".to_owned(), title_of);
            div()
                .id(SharedString::from(format!("m-block-{}", b.id)))
                .pl(px(pad))
                .pr(px(14.))
                .py(px(6.))
                .flex()
                .items_center()
                .gap(px(8.))
                .cursor_pointer()
                .child(icon("link", 14., t.muted))
                .child(div().underline().child(name))
                .when_some(target, |d, p| {
                    d.on_click(cx.listener(move |this, _, _, cx| this.lib_open(p, cx)))
                })
                .test_support()
                .into_any_element()
        }
        BlockKind::File => {
            let file = b
                .target
                .as_deref()
                .and_then(|x| x.strip_prefix("page:"))
                .and_then(|x| x.parse().ok())
                .map(PageId);
            let info = file
                .and_then(|p| s.lib.nodes.get(&p))
                .and_then(|n| n.meta.file.clone().map(|f| (title_of(n), f)));
            match info {
                Some((name, f)) => div()
                    .id(SharedString::from(format!("m-block-{}", b.id)))
                    .mx(px(pad))
                    .my(px(6.))
                    .px(px(12.))
                    .py(px(10.))
                    .rounded(RADIUS)
                    .bg(t.surface)
                    .border_1()
                    .border_color(t.line)
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(icon(
                        if library::FileType::of(&f.ext) == library::FileType::Image {
                            "image"
                        } else {
                            "file"
                        },
                        18.,
                        t.muted,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(div().font_weight(FontWeight::MEDIUM).child(name))
                            .child(div().text_size(TEXT_SM).text_color(t.faint).child(format!(
                                "{} · {}",
                                cleis_core::library::FileType::of(&f.ext).name(),
                                size_text(f.size)
                            ))),
                    )
                    .when_some(
                        file.filter(|_| library::FileType::of(&f.ext) == library::FileType::Image),
                        |d, p| {
                            d.cursor_pointer().on_click(
                                cx.listener(move |this, _, _, cx| this.open_picture(p, cx)),
                            )
                        },
                    )
                    .test_support()
                    .into_any_element(),
                None => div().into_any_element(),
            }
        }
        BlockKind::Grid => {
            let mut g = div()
                .id(SharedString::from(format!("m-block-{}", b.id)))
                .mx(px(pad))
                .my(px(6.))
                .overflow_x_scroll()
                .flex()
                .flex_col();
            for (ri, r) in b.children.iter().enumerate() {
                let mut line = div().flex();
                for c in &r.children {
                    line = line.child(
                        div()
                            .w(px(120.))
                            .flex_none()
                            .px(px(8.))
                            .py(px(6.))
                            .border_1()
                            .border_color(t.line)
                            .when(ri == 0 && b.checked, |d| {
                                d.font_weight(FontWeight::SEMIBOLD).bg(t.surface)
                            })
                            .child(styled(&c.text, t)),
                    );
                }
                g = g.child(line);
            }
            g.test_support().into_any_element()
        }
        BlockKind::Tasks => tasks_view(s, page, t, cx).into_any_element(),
        BlockKind::Pages => {
            let mut d = div().flex().flex_col();
            for k in children(s, Some(page), None) {
                if let Some(n) = s.lib.nodes.get(&k) {
                    d = d.child(
                        div()
                            .id(SharedString::from(format!("m-sub-{k}")))
                            .pl(px(pad))
                            .py(px(6.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .cursor_pointer()
                            .child(icon(node_icon(n), 14., t.muted))
                            .child(title_of(n))
                            .on_click(cx.listener(move |this, _, _, cx| this.lib_open(k, cx)))
                            .test_support(),
                    );
                }
            }
            d.into_any_element()
        }
        BlockKind::Tabs | BlockKind::Columns => {
            let mut d = div().flex().flex_col();
            for tab in &b.tabs {
                if !tab.title.trim().is_empty() {
                    d = d.child(ui::section(&tab.title, t));
                }
                d = d.child(blocks_view(s, page, &tab.children, depth, t, cx));
            }
            d.into_any_element()
        }
        BlockKind::Synced => blocks_view(s, page, &b.children, depth, t, cx).into_any_element(),
        BlockKind::Bookmark => div()
            .id(SharedString::from(format!("m-block-{}", b.id)))
            .mx(px(pad))
            .my(px(6.))
            .px(px(12.))
            .py(px(10.))
            .rounded(RADIUS)
            .bg(t.surface)
            .flex()
            .flex_col()
            .cursor_pointer()
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .child(if b.text.is_empty() {
                        b.target.clone().unwrap_or_default()
                    } else {
                        b.text.clone()
                    }),
            )
            .child(
                div()
                    .text_size(TEXT_SM)
                    .text_color(t.faint)
                    .child(b.icon.clone().unwrap_or_default()),
            )
            .when_some(b.target.clone(), |d, url| {
                d.on_click(
                    cx.listener(move |_, _, _, cx| cx.open_url(&crate::item::site_url(&url))),
                )
            })
            .test_support()
            .into_any_element(),
        BlockKind::Row
        | BlockKind::TableView
        | BlockKind::Folder
        | BlockKind::Toc
        | BlockKind::Comments
        | BlockKind::Equation => {
            if b.text.trim().is_empty() {
                div().into_any_element()
            } else {
                text_line(styled(&b.text, t), TEXT_MD, FontWeight::NORMAL).into_any_element()
            }
        }
        BlockKind::Text => text_line(styled(&b.text, t), TEXT_MD, FontWeight::NORMAL)
            .on_click(tap(page, bid.clone(), cx))
            .test_support()
            .into_any_element(),
    };
    el
}

/// A text block tapped: written.
fn tap(
    page: PageId,
    block: String,
    cx: &mut Context<MobileApp>,
) -> impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static {
    cx.listener(move |this, _, window, cx| this.edit_block(page, &block, window, cx))
}

fn size_text(n: u64) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 1024 * 1024 {
        crate::trf!("{} KB", n / 1024)
    } else {
        format!("{:.1} MB", n as f64 / (1024. * 1024.))
    }
}

/// A callout's or a quote's text, then what it holds (22/12/2026).
fn framed(s: &Session, page: PageId, b: &Block, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let own = !b.text.is_empty() || b.children.is_empty();
    div()
        .when(own, |d| {
            d.child(
                div()
                    .id(SharedString::from(format!("m-frame-text-{}", b.id)))
                    .cursor_pointer()
                    .child(styled(&b.text, t))
                    .on_click(tap(page, b.id.clone(), cx))
                    .test_support(),
            )
        })
        .when(!b.children.is_empty(), |d| {
            // Its lines keep their own margin: taken back, the frame has one.
            d.child(
                div()
                    .ml(px(-14.))
                    .child(blocks_view(s, page, &b.children, 0, t, cx)),
            )
        })
}

fn blocks_view(
    s: &Session,
    page: PageId,
    blocks: &[Block],
    depth: usize,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> Div {
    let mut d = div().flex().flex_col();
    let mut number = 0;
    for b in blocks {
        number = if b.kind == BlockKind::Number {
            number + 1
        } else {
            0
        };
        d = d.child(block_view(s, page, b, depth, number, t, cx));
    }
    d
}

/// The calendar's tasks of a page (a project's tasks), ticked with a tap.
fn tasks_view(s: &Session, page: PageId, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let tasks: Vec<_> = s.tasks.iter().filter(|x| x.page == Some(page)).collect();
    let mut d = div().flex().flex_col();
    if tasks.is_empty() {
        return d;
    }
    d = d.child(ui::section(tr("Tasks"), t));
    for k in tasks {
        let (id, done) = (k.id, k.done.is_some());
        d = d.child(
            div()
                .id(SharedString::from(format!("m-page-task-{id}")))
                .px(px(18.))
                .py(px(6.))
                .flex()
                .items_center()
                .gap(px(10.))
                .cursor_pointer()
                .child(
                    div()
                        .size(px(18.))
                        .rounded(px(5.))
                        .border_1()
                        .border_color(if done { t.accent } else { t.line_strong })
                        .when(done, |x| x.bg(t.accent))
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(done, |x| x.child(icon("check", 12., gpui_kit::white()))),
                )
                .child(
                    div()
                        .when(done, |x| x.text_color(t.faint).line_through())
                        .child(k.title.clone()),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.task_done(id, cx)))
                .test_support(),
        );
    }
    d
}

/// A page (78d, 78i "A row"): its icon and title (tapped to write it); a table's row shows its
/// fields first; its blocks; the bar above the keyboard while a block is written.
fn page_screen(s: &Session, id: PageId, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let n = &s.lib.nodes[&id];
    let blocks = n.doc.blocks();
    let parent_table = n
        .meta
        .parent
        .and_then(|p| s.lib.nodes.get(&p))
        .filter(|p| p.meta.kind == NodeKind::Table);
    let mut fields_el = None;
    let mut number = String::new();
    if let Some(table) = parent_table {
        let fields = table.doc.fields();
        let cells = n.doc.cells();
        number = library::number_in(&fields, &cells);
        let mut g = ui::group(t);
        for f in fields
            .iter()
            .filter(|f| f.kind != FieldKind::Title && f.id != "no")
        {
            let v = cell_text(s, id, f, &cells);
            let value: AnyElement = match (&f.kind, cells.get(&f.id)) {
                (FieldKind::Choice { options }, Some(Cell::Choice(c))) => {
                    match options.iter().find(|o| &o.id == c) {
                        Some(o) => {
                            let (bg, fg) = tone(t, o.tone.as_deref());
                            chip(o.label.clone(), bg, fg).into_any_element()
                        }
                        None => div().into_any_element(),
                    }
                }
                _ => div().child(v).into_any_element(),
            };
            g = g.child(
                div()
                    .id(SharedString::from(format!("m-field-{}", f.id)))
                    .min_h(px(46.))
                    .px(px(14.))
                    .py(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .border_b_1()
                    .border_color(t.line)
                    .child(
                        div()
                            .w(px(96.))
                            .flex_none()
                            .text_size(TEXT_SM)
                            .text_color(t.faint)
                            .child(f.name.clone()),
                    )
                    .child(div().flex_1().min_w_0().child(value))
                    .test_support(),
            );
        }
        fields_el = Some(g);
    }
    let editing_title = s
        .lib
        .title
        .as_ref()
        .filter(|(p, _)| *p == id)
        .map(|(_, i)| i.clone());
    let title_el: AnyElement = match editing_title {
        Some(input) => div()
            .px(px(14.))
            .child(Input::new(&input).id("m-page-title-box").large())
            .into_any_element(),
        None => div()
            .id("m-page-title")
            .px(px(18.))
            .text_size(px(24.))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .when(n.meta.title.trim().is_empty(), |d| d.text_color(t.faint))
            .child(title_of(n))
            .on_click(cx.listener(move |this, _, window, cx| this.edit_title(id, window, cx)))
            .test_support()
            .into_any_element(),
    };
    let editing = s.lib.editing.as_ref().is_some_and(|e| e.page == id);
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(back_bar(s, id, t, cx))
        .child(
            div()
                .id("m-page-body")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
                .pb(px(30.))
                .when_some(emoji(n), |d, e| {
                    d.child(div().px(px(18.)).text_size(px(34.)).child(e))
                })
                .when(!number.is_empty(), |d| {
                    d.child(
                        div()
                            .px(px(18.))
                            .text_size(TEXT_SM)
                            .text_color(t.faint)
                            .child(number),
                    )
                })
                .child(title_el)
                .children(fields_el)
                .child(div().h(px(8.)))
                .child(blocks_view(s, id, &blocks, 0, t, cx))
                .when(!blocks.iter().any(|b| b.kind == BlockKind::Tasks), |d| {
                    d.child(tasks_view(s, id, t, cx))
                })
                .child(
                    div()
                        .id("m-page-end")
                        .h(px(80.))
                        .cursor_text()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            // A tap under the blocks writes a new line at the end.
                            this.commit_block(cx);
                            let b = Block::new(BlockKind::Text, "");
                            if let Some(bid) = this.lib_change(id, |d| d.insert(Place::End, &b), cx)
                            {
                                this.edit_block(id, &bid, window, cx);
                            }
                        }))
                        .test_support(),
                ),
        )
        .when(editing, |d| d.child(edit_bar(t, cx)))
}

/// The bar above the keyboard (78d): add, bold, list, to-do, heading, delete, done.
fn edit_bar(t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let b = |id: &str, ic: &str| round_button(id.to_owned(), ic, t);
    div()
        .h(px(46.))
        .px(px(8.))
        .flex()
        .items_center()
        .justify_between()
        .border_t_1()
        .border_color(t.line)
        .bg(t.surface)
        .child(
            b("m-bar-add", "plus")
                .on_click(
                    cx.listener(|this, _, _, cx| this.set(cx, |s| s.sheet = Some(Sheet::Insert))),
                )
                .test_support(),
        )
        .child(
            b("m-bar-bold", "text")
                .on_click(cx.listener(|this, _, window, cx| this.block_bold(window, cx)))
                .test_support(),
        )
        .child(
            b("m-bar-list", "bullets")
                .on_click(
                    cx.listener(|this, _, window, cx| {
                        this.block_kind(BlockKind::Bullet, window, cx)
                    }),
                )
                .test_support(),
        )
        .child(
            b("m-bar-todo", "checkbox")
                .on_click(
                    cx.listener(|this, _, window, cx| this.block_kind(BlockKind::Task, window, cx)),
                )
                .test_support(),
        )
        .child(
            b("m-bar-heading", "heading")
                .on_click(
                    cx.listener(|this, _, window, cx| this.block_kind(BlockKind::H2, window, cx)),
                )
                .test_support(),
        )
        .child(
            b("m-bar-delete", "trash")
                .on_click(cx.listener(|this, _, _, cx| this.block_remove(cx)))
                .test_support(),
        )
        .child(
            b("m-bar-done", "check")
                .on_click(cx.listener(|this, _, _, cx| this.commit_block(cx)))
                .test_support(),
        )
}

/// "+" (78i "Insert"): the blocks in groups.
pub fn insert_sheet(s: &Session, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    const TABS: [&str; 4] = ["Basic", "Media", "Tables", "Links"];
    let tab = s.lib.insert_tab.min(TABS.len() - 1);
    let mut head = div()
        .mx(px(14.))
        .mb(px(8.))
        .p(px(3.))
        .rounded(px(10.))
        .bg(t.bg)
        .flex()
        .gap(px(2.));
    for (i, name) in TABS.iter().enumerate() {
        head = head.child(
            div()
                .id(SharedString::from(format!(
                    "m-ins-tab-{}",
                    name.to_lowercase()
                )))
                .flex_1()
                .h(px(32.))
                .rounded(px(8.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(TEXT_SM)
                .cursor_pointer()
                .when(i == tab, |d| {
                    d.bg(t.raised).font_weight(FontWeight::SEMIBOLD)
                })
                .child(*name)
                .on_click(cx.listener(move |this, _, _, cx| this.lib(cx, |l| l.insert_tab = i)))
                .test_support(),
        );
    }
    let mut d = div().flex().flex_col().child(head);
    let line = |id: &str, ic: &str, label: &str, hint: &str| {
        div()
            .id(SharedString::from(id.to_owned()))
            .h(px(44.))
            .mx(px(10.))
            .px(px(12.))
            .rounded(px(10.))
            .flex()
            .items_center()
            .gap(px(12.))
            .cursor_pointer()
            .active(|d| d.bg(t.hover))
            .child(icon(ic, 15., t.muted))
            .child(div().flex_1().child(label.to_owned()))
            .child(
                div()
                    .text_size(TEXT_SM)
                    .text_color(t.faint)
                    .child(hint.to_owned()),
            )
    };
    match tab {
        0 => {
            for (key, ic, label, hint, kind) in [
                ("text", "text", "Text", "", BlockKind::Text),
                ("bullet", "bullets", "Bulleted list", "-", BlockKind::Bullet),
                (
                    "number",
                    "numbers",
                    "Numbered list",
                    "1.",
                    BlockKind::Number,
                ),
                ("todo", "checkbox", "To-do", "[]", BlockKind::Task),
                ("heading", "heading", "Heading", "#", BlockKind::H2),
                ("toggle", "caretR", "Toggle", ">", BlockKind::Toggle),
                ("quote", "quote", "Quote", "\"", BlockKind::Quote),
                ("callout", "callout", "Callout", "", BlockKind::Callout),
                ("code", "code", "Code", "```", BlockKind::Code),
                ("divider", "minus", "Divider", "---", BlockKind::Divider),
            ] {
                d = d.child(
                    line(&format!("m-ins-{key}"), ic, label, hint)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.insert_block(kind, window, cx)
                        }))
                        .test_support(),
                );
            }
        }
        1 => {
            d = d.child(
                line("m-ins-pictures", "image", "Pictures", "")
                    .on_click(cx.listener(|this, _, window, cx| this.insert_pictures(window, cx)))
                    .test_support(),
            );
        }
        2 => {
            d = d.child(
                line("m-ins-grid", "table", "Simple table", "3 × 3")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.insert_block(BlockKind::Grid, window, cx)
                    }))
                    .test_support(),
            );
        }
        _ => {
            let here = s.lib.shown();
            let mut pages: Vec<(PageId, String)> = s
                .lib
                .nodes
                .iter()
                .filter(|(id, n)| {
                    Some(**id) != here
                        && n.meta.trashed.is_none()
                        && !n.meta.template
                        && n.meta.kind != NodeKind::File
                })
                .map(|(id, n)| (*id, title_of(n)))
                .collect();
            pages.sort_by(|a, b| a.1.cmp(&b.1));
            for (p, name) in pages.into_iter().take(30) {
                d = d.child(
                    line(&format!("m-ins-link-{p}"), "link", &name, "")
                        .on_click(cx.listener(move |this, _, _, cx| this.insert_link(p, cx)))
                        .test_support(),
                );
            }
        }
    }
    d.child(div().id("m-insert").test_support())
}

/// Ask before a page with pages under it goes to the trash (78n).
pub fn trash_sheet(s: &Session, id: PageId, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let n = children(s, Some(id), None).len();
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .px(px(22.))
                .pb(px(6.))
                .text_size(TEXT_LG)
                .font_weight(FontWeight::SEMIBOLD)
                .child(tr("Move to trash?")),
        )
        .child(
            div()
                .px(px(22.))
                .pb(px(16.))
                .text_size(TEXT_SM)
                .text_color(t.muted)
                .child(format!(
                    "{} under it go with it.",
                    crate::i18n::plural(n, "page", "pages")
                )),
        )
        .child(
            ui::wide("m-libtrash-yes", tr("Move to trash"), true, t)
                .bg(t.danger)
                .text_color(t.bg)
                .on_click(cx.listener(move |this, _, _, cx| this.lib_trash(id, cx)))
                .test_support(),
        )
}

/// The Library tab: the tree, a folder, a table or a page.
pub fn library_screen(
    s: &Session,
    t: &Tokens,
    window: &mut Window,
    cx: &mut Context<MobileApp>,
) -> AnyElement {
    let width = f32::from(window.viewport_size().width);
    match s
        .lib
        .shown()
        .and_then(|id| s.lib.nodes.get(&id).map(|n| (id, n.meta.kind)))
    {
        None => home_screen(s, t, width, cx).into_any_element(),
        Some((id, NodeKind::Folder)) => folder_screen(s, id, t, width, cx).into_any_element(),
        Some((id, NodeKind::Table)) => table_screen(s, id, t, cx).into_any_element(),
        Some((id, _)) => page_screen(s, id, t, cx).into_any_element(),
    }
}

// ---------- Pictures from the phone (78i "Media", D-295) ----------

/// A file's content kept in sealed pieces of the vault (as the computer does, D-157).
pub fn store_file(
    vault: &cleis_store::Vault,
    space: SpaceId,
    id: PageId,
    name: &str,
    bytes: &[u8],
) -> Result<library::FileInfo, String> {
    use sha2::Digest;
    let key = vault.blob_key(space).map_err(|e| e.to_string())?;
    let pieces: Vec<&[u8]> = if bytes.is_empty() {
        vec![&[]]
    } else {
        bytes.chunks(library::CHUNK).collect()
    };
    for (n, p) in pieces.iter().enumerate() {
        let sealed = key.seal(id, n as u32, p).map_err(|e| e.to_string())?;
        vault
            .put_sealed_blob(space, id, n as u32, &sealed)
            .map_err(|e| e.to_string())?;
    }
    let ext = std::path::Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_lowercase();
    let hash = sha2::Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(library::FileInfo {
        size: bytes.len() as u64,
        ext,
        hash,
        chunks: pieces.len() as u32,
    })
}

impl MobileApp {
    /// "+" › Media › Pictures: the phone's picker; the pictures chosen are added under the
    /// block being written (or at the end of the page).
    pub fn insert_pictures(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.java.call("pickImages", &[]).is_none() {
            return;
        }
        if let Some(s) = self.session() {
            s.sheet = None;
        }
        cx.spawn_in(window, async move |this, cx| {
            // The picker answers when the person comes back (five minutes at most).
            for _ in 0..1000 {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(300))
                    .await;
                let got = this
                    .update(cx, |this, _| this.java.call("takePicked", &[]))
                    .ok()
                    .flatten();
                if let Some(list) = got {
                    let paths: Vec<std::path::PathBuf> = list
                        .lines()
                        .filter(|l| !l.is_empty())
                        .map(std::path::PathBuf::from)
                        .collect();
                    this.update(cx, |this, cx| this.add_files(&paths, cx)).ok();
                    return;
                }
            }
        })
        .detach();
    }

    /// Files on this phone added to the page shown, each a file of the page and a block;
    /// the copies the picker made are erased once kept.
    pub fn add_files(&mut self, paths: &[std::path::PathBuf], cx: &mut Context<Self>) {
        let Some(page) = self.session().and_then(|s| s.lib.shown()) else {
            return;
        };
        let after = self
            .session()
            .and_then(|s| s.lib.editing.as_ref().map(|e| e.block.clone()));
        self.commit_block(cx);
        let mut blocks = vec![];
        if let Some(s) = self.session() {
            let Some(space) = s.lib.nodes.get(&page).map(|n| n.space) else {
                return;
            };
            for (k, p) in paths.iter().enumerate() {
                let Ok(bytes) = std::fs::read(p) else {
                    continue;
                };
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Picture".into());
                // The picker's copies are named "<n>-<name>": the name alone is kept.
                let name = name
                    .split_once('-')
                    .filter(|(n, _)| n.chars().all(|c| c.is_ascii_digit()))
                    .map_or(name.clone(), |(_, rest)| rest.to_owned());
                let id = PageId::new();
                let Ok(info) = store_file(&s.vault, space, id, &name, &bytes) else {
                    continue;
                };
                let doc = PageDoc::new_file(id, &name, Some(page), &info);
                let ty = library::FileType::of(&info.ext);
                let _ = doc.set_icon(Some(&format!("cleis:{}", ty.icon())));
                let _ = doc.set_order(k as f64);
                let meta = doc.meta_info();
                let _ = s
                    .vault
                    .put_page(id, space, cleis_core::now(), &doc.to_bytes());
                s.lib.nodes.insert(id, LibNode { space, doc, meta });
                let mut b = Block::new(BlockKind::File, "");
                b.target = Some(format!("page:{id}"));
                blocks.push(b);
                let _ = std::fs::remove_file(p);
            }
            s.dirty = true;
            s.sheet = None;
            s.toast =
                Some(crate::i18n::plural(blocks.len(), "picture added", "pictures added").into());
        }
        if blocks.is_empty() {
            cx.notify();
            return;
        }
        self.lib_change(
            page,
            |d| {
                let mut place = after.map_or(Place::End, Place::After);
                let mut last = None;
                for b in &blocks {
                    last = d.insert(place.clone(), b).ok();
                    if let Some(id) = &last {
                        place = Place::After(id.clone());
                    }
                }
                last.ok_or(library::PageError::NoBlock)
            },
            cx,
        );
        cx.notify();
    }
}

impl MobileApp {
    /// A picture of the page shown whole (D-295): read and checked away from the screen.
    pub fn open_picture(&mut self, file: PageId, cx: &mut Context<Self>) {
        use sha2::Digest;
        let Some(s) = self.session() else { return };
        let Some(n) = s.lib.nodes.get(&file) else {
            return;
        };
        let Some(info) = n.meta.file.clone() else {
            return;
        };
        let name = title_of(n);
        let Ok(key) = s.vault.blob_key(n.space) else {
            return;
        };
        let mut pieces = vec![];
        for k in 0..info.chunks {
            match s.vault.sealed_blob(file, k) {
                Ok(Some((_, b))) => pieces.push(b),
                _ => {
                    s.toast = Some(tr("This file has not come yet").into());
                    cx.notify();
                    return;
                }
            }
        }
        let task = cx.background_spawn(async move {
            let mut out = vec![];
            for (k, p) in pieces.iter().enumerate() {
                out.extend(key.open(file, k as u32, p).map_err(|e| e.to_string())?);
            }
            let hash: String = sha2::Sha256::digest(&out)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            if hash != info.hash {
                return Err("damaged".to_owned());
            }
            let mut img = image::load_from_memory(&out)
                .map_err(|e| e.to_string())?
                .into_rgba8();
            // GPUI draws BGRA.
            for px in img.pixels_mut() {
                px.0.swap(0, 2);
            }
            Ok(std::sync::Arc::new(gpui_kit::RenderImage::new(vec![
                image::Frame::new(img),
            ])))
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |this, cx| {
                if let Some(s) = this.session() {
                    match r {
                        Ok(img) => s.lib.picture = Some((name, img)),
                        Err(_) => s.toast = Some(tr("This file is damaged").into()),
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// The picture open over the page (tap to close).
pub fn picture_layer(
    s: &Session,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> Option<gpui_kit::AnyElement> {
    let (name, img) = s.lib.picture.clone()?;
    Some(
        div()
            .id("m-picture")
            .absolute()
            .inset_0()
            .bg(gpui_kit::black())
            .occlude()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(48.))
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_color(gpui_kit::white())
                    .child(div().truncate().child(name))
                    .child(
                        div()
                            .id("m-picture-close")
                            .p(px(8.))
                            .cursor_pointer()
                            .child(icon("x", 18., gpui_kit::white()))
                            .on_click(
                                cx.listener(|this, _, _, cx| this.lib(cx, |l| l.picture = None)),
                            )
                            .test_support(),
                    ),
            )
            .child(
                div().flex_1().min_h_0().p(px(8.)).child(
                    gpui_kit::img(img)
                        .size_full()
                        .object_fit(gpui_kit::ObjectFit::Contain),
                ),
            )
            .child(div().h(px(24.)).bg(t.scrim.opacity(0.)))
            .test_support()
            .into_any_element(),
    )
}
