//! A Library page's blocks (D-132, D-151; mockups Lib-Wiki, Lib-Project, Lib-Insert): text,
//! headings, lists, task boxes, toggles, callouts, code, tabs, a table shown in the page, links,
//! a project's tasks and notes. One block is typed in at a time (a box over its text); the
//! others are drawn with their marks applied. "/" in a block opens the menu of kinds; Markdown
//! shortcuts at the start of a line work too ("# ", "- ", "[] ", "> ", "```").

use super::library::{Editing, LibraryUi, Node, Slash, SlashMode, page_icon, title_of};
use crate::app::{CleisApp, Session};
use crate::i18n::tr;
use crate::theme::*;
use crate::ui::*;
use cleis_core::library::{Block, BlockKind, NodeKind, Place, Target};
use cleis_core::{PageId, TaskId};
use gpui_kit::TestSupportExt;
use gpui_kit::component::input::{
    Backspace, Escape, Indent, IndentInline, InputEvent, InputState, MoveDown, MoveUp, Outdent,
    OutdentInline, Redo, Textarea, TextareaState, Undo,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, FontStyle, FontWeight, HighlightStyle, MouseButton, SharedString,
    StrikethroughStyle, StyledText, Window, div, px,
};

const LINE: f32 = 24.;

/// The kinds offered by "/" (mockup Lib-Insert), with their words to filter.
const KINDS: &[(BlockKind, &str, &str, &str)] = &[
    (BlockKind::Text, "Text", "text", "text texte paragraph"),
    (BlockKind::H1, "Heading 1", "heading", "heading titre h1 #"),
    (BlockKind::H2, "Heading 2", "heading", "heading titre h2 ##"),
    (
        BlockKind::H3,
        "Heading 3",
        "heading",
        "heading titre h3 ###",
    ),
    (BlockKind::Task, "Task", "checkbox", "task tâche todo case"),
    (
        BlockKind::Bullet,
        "Bulleted list",
        "bullets",
        "bullet list liste puces",
    ),
    (
        BlockKind::Number,
        "Numbered list",
        "numbers",
        "numbered list liste numéros",
    ),
    (
        BlockKind::Toggle,
        "Toggle",
        "toggle",
        "toggle replier déplier",
    ),
    (BlockKind::Callout, "Callout", "callout", "callout encadré"),
    (BlockKind::Quote, "Quote", "quote", "quote citation"),
    (BlockKind::Code, "Code", "code", "code"),
    (
        BlockKind::Divider,
        "Divider",
        "minus",
        "divider séparateur ligne",
    ),
    (BlockKind::Tabs, "Tabs", "tabs", "tabs onglets étapes steps"),
    (
        BlockKind::TableView,
        "Table of a list",
        "table",
        "table view vue tableau liste linked",
    ),
    (
        BlockKind::Tasks,
        "Tasks of this page",
        "checkbox",
        "tasks tâches calendar calendrier",
    ),
    (
        BlockKind::Pages,
        "Pages under this one",
        "file",
        "pages sous-pages notes",
    ),
    (
        BlockKind::Link,
        "Link to a page, task, contact…",
        "chain",
        "link lien page task contact @",
    ),
];

/// What "/" offers for `query` (the words typed after it).
pub fn slash_kinds(query: &str) -> Vec<(BlockKind, &'static str, &'static str)> {
    let q = cleis_core::text::fold(query.trim());
    KINDS
        .iter()
        .filter(|(_, name, _, words)| {
            q.is_empty()
                || cleis_core::text::fold(name).contains(&q)
                || cleis_core::text::fold(words)
                    .split(' ')
                    .any(|w| w.starts_with(&q))
                || cleis_core::text::fold(&crate::i18n::tr_dynamic(name)).contains(&q)
        })
        .map(|(k, n, i, _)| (*k, *n, *i))
        .collect()
}

/// What a link can point at, for `query`: pages, then tasks, then contacts.
pub fn link_targets(s: &Session, query: &str) -> Vec<(Target, String, &'static str)> {
    let q = cleis_core::text::fold(query.trim());
    let hit = |t: &str| q.is_empty() || cleis_core::text::fold(t).contains(&q);
    let mut v = vec![];
    for (id, n) in &s.library.nodes {
        if !n.meta.template && n.meta.trashed.is_none() && hit(&n.meta.title) {
            v.push((Target::Page(*id), title_of(&s.library, *id), "file"));
        }
    }
    for k in &s.agenda.tasks {
        if k.done.is_none() && hit(&k.title) {
            v.push((Target::Task(k.id), k.title.clone(), "checkbox"));
        }
    }
    for c in &s.contacts {
        let name = c.display_name();
        if hit(&name) {
            v.push((Target::Contact(c.id), name, "user"));
        }
    }
    v.truncate(12);
    v
}

/// The tables one can show in a page.
pub fn table_targets(s: &Session, query: &str) -> Vec<(PageId, String)> {
    let q = cleis_core::text::fold(query.trim());
    s.library
        .nodes
        .iter()
        .filter(|(_, n)| {
            n.meta.kind == NodeKind::Table
                && n.meta.trashed.is_none()
                && !n.meta.template
                && (q.is_empty() || cleis_core::text::fold(&n.meta.title).contains(&q))
        })
        .map(|(id, _)| (*id, title_of(&s.library, *id)))
        .collect()
}

pub fn blocks(s: &Session, id: PageId, n: &Node, t: &Tokens, cx: &mut Context<CleisApp>) -> Div {
    let space = n.space;
    let mut col = div().flex().flex_col().gap(px(2.));
    if n.blocks.is_empty() && n.meta.kind == NodeKind::Page {
        // A page with nothing yet: the templates, then a line to type in (mockup Lib-Insert).
        let mut cards = div().flex().flex_wrap().gap(px(10.));
        for tpl in [
            cleis_core::templates::Template::MeetingNotes,
            cleis_core::templates::Template::Workflow,
            cleis_core::templates::Template::ProjectPage,
        ] {
            cards = cards.child(super::library::template_card(
                &format!("lib-fill-{}", tpl.key()),
                t,
                Some(tpl.icon()),
                NodeKind::Page,
                crate::i18n::tr_dynamic(tpl.name()),
                crate::i18n::tr_dynamic(tpl.blurb()),
                false,
                cx.listener(move |this, _, window, cx| {
                    this.fill_from_template(id, tpl, window, cx)
                }),
            ));
        }
        let own: Vec<PageId> = s
            .library
            .nodes
            .iter()
            .filter(|(_, x)| x.meta.template && x.meta.trashed.is_none())
            .map(|(k, _)| *k)
            .take(3)
            .collect();
        for o in own {
            let x = &s.library.nodes[&o];
            cards = cards.child(super::library::template_card(
                &format!("lib-fill-own-{o}"),
                t,
                x.meta.icon.as_deref(),
                x.meta.kind,
                title_of(&s.library, o),
                tr("Template of the team").into(),
                false,
                cx.listener(move |this, _, window, cx| this.fill_from_own(id, o, window, cx)),
            ));
        }
        col = col
            .child(
                div()
                    .pb(px(6.))
                    .text_size(TEXT_XS)
                    .font_weight(W_STRONG)
                    .text_color(t.text_muted)
                    .child(tr("Start from a template")),
            )
            .child(cards)
            .child(
                div()
                    .id("lib-first-line")
                    .mt(px(16.))
                    .h(px(LINE + 8.))
                    .flex()
                    .items_center()
                    .cursor_text()
                    .text_color(t.text_faint)
                    .child(tr("Type / for blocks, or just write"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.focus_first_block(id, window, cx)
                    }))
                    .test_support(),
            );
        return col;
    }
    col = col.child(list(s, id, space, &n.blocks, 0, t, cx));
    // A click below the last block types at the end of the page.
    col.child(
        div()
            .id("lib-page-end")
            .h(px(80.))
            .cursor_text()
            .on_click(cx.listener(move |this, _, window, cx| this.type_at_end(id, window, cx)))
            .test_support(),
    )
}

fn list(
    s: &Session,
    page: PageId,
    space: cleis_core::SpaceId,
    items: &[Block],
    depth: usize,
    t: &Tokens,
    cx: &mut Context<CleisApp>,
) -> Div {
    let mut d = div().flex().flex_col().gap(px(2.));
    let mut number = 0;
    for b in items {
        number = if b.kind == BlockKind::Number {
            number + 1
        } else {
            0
        };
        d = d.child(block_row(s, page, space, b, number, depth, t, cx));
    }
    d
}

/// A block dragged by its handle.
#[derive(Clone)]
pub struct BlockDrag {
    pub page: PageId,
    pub block: String,
    pub label: String,
}

#[allow(clippy::too_many_arguments)]
fn block_row(
    s: &Session,
    page: PageId,
    space: cleis_core::SpaceId,
    b: &Block,
    number: usize,
    depth: usize,
    t: &Tokens,
    cx: &mut Context<CleisApp>,
) -> AnyElement {
    let id = b.id.clone();
    let group: SharedString = format!("blk-{id}-g").into();
    let editing = s
        .library
        .editing
        .as_ref()
        .is_some_and(|e| e.page == page && e.block == id);
    let (size, weight, top) = match b.kind {
        BlockKind::H1 => (26., W_STRONG, 18.),
        BlockKind::H2 => (20., W_STRONG, 14.),
        BlockKind::H3 => (16., W_STRONG, 8.),
        _ => (15., FontWeight(400.), 0.),
    };
    let line = (size * 1.5_f32).round().max(LINE);
    let tone = b.color.as_deref().map(|c| tone_color(t, c));
    let prefix: Option<AnyElement> = match b.kind {
        BlockKind::Bullet => Some(
            div()
                .w(px(22.))
                .h(px(line))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(div().size(px(5.)).rounded_full().bg(t.text))
                .into_any_element(),
        ),
        BlockKind::Number => Some(
            div()
                .w(px(22.))
                .h(px(line))
                .flex_none()
                .flex()
                .items_center()
                .text_color(t.text_muted)
                .child(format!("{number}."))
                .into_any_element(),
        ),
        BlockKind::Task => {
            let bid = id.clone();
            let has_task = cleis_core::library::task_target(b).is_some();
            Some(
                div()
                    .id(SharedString::from(format!("blk-check-{id}")))
                    .w(px(26.))
                    .h(px(line))
                    .flex_none()
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .child(super::library::check_box(t, b.checked))
                    .when(has_task, |d| {
                        d.tooltip(|window, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(tr("Also in the calendar"))
                                .build(window, cx)
                        })
                    })
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.toggle_block_check(page, &bid, cx)),
                    )
                    .test_support()
                    .into_any_element(),
            )
        }
        BlockKind::Toggle => {
            let bid = id.clone();
            Some(
                div()
                    .id(SharedString::from(format!("blk-fold-{id}")))
                    .w(px(22.))
                    .h(px(line))
                    .flex_none()
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .child(icon(
                        if b.collapsed { "chevronR" } else { "chevron" },
                        14.,
                        t.text_muted,
                    ))
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.toggle_block_fold(page, &bid, cx)),
                    )
                    .test_support()
                    .into_any_element(),
            )
        }
        _ => None,
    };
    let content: AnyElement = match b.kind {
        BlockKind::Divider => div()
            .h(px(LINE))
            .w_full()
            .flex()
            .items_center()
            .child(div().h(px(1.)).w_full().bg(t.line_strong))
            .into_any_element(),
        BlockKind::Tabs => tabs_block(s, page, space, b, depth, t, cx).into_any_element(),
        BlockKind::TableView => super::lib_table::embedded(s, page, b, t, cx).into_any_element(),
        BlockKind::Link => link_block(s, page, b, t, cx).into_any_element(),
        BlockKind::Tasks => tasks_block(s, page, t, cx).into_any_element(),
        BlockKind::Pages => pages_block(s, page, space, t, cx).into_any_element(),
        BlockKind::Callout => {
            let bid = id.clone();
            let emoji = b.icon.clone().unwrap_or_else(|| "💡".into());
            div()
                .w_full()
                .flex()
                .gap(px(10.))
                .p(px(12.))
                .rounded(RADIUS_MD)
                .bg(tone.map(|c| c.opacity(0.10)).unwrap_or(t.surface))
                .border_1()
                .border_color(t.line)
                .child(
                    div()
                        .id(SharedString::from(format!("blk-callout-icon-{id}")))
                        .flex_none()
                        .text_size(px(18.))
                        .cursor_pointer()
                        .child(emoji)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_icon_picker(
                                super::library::IconFor::Callout(page, bid.clone()),
                                window,
                                cx,
                            )
                        }))
                        .test_support(),
                )
                .child(div().flex_1().min_w_0().child(text_view(
                    s,
                    page,
                    b,
                    editing,
                    15.,
                    FontWeight(400.),
                    None,
                    t,
                    cx,
                )))
                .into_any_element()
        }
        BlockKind::Quote => div()
            .w_full()
            .pl(px(12.))
            .border_l_2()
            .border_color(t.line_strong)
            .child(text_view(
                s,
                page,
                b,
                editing,
                15.,
                FontWeight(400.),
                tone,
                t,
                cx,
            ))
            .into_any_element(),
        BlockKind::Code => div()
            .w_full()
            .p(px(10.))
            .rounded(RADIUS_MD)
            .bg(t.surface)
            .border_1()
            .border_color(t.line)
            .font_family(FONT_MONO)
            .text_size(TEXT_SM)
            .child(text_view(
                s,
                page,
                b,
                editing,
                13.,
                FontWeight(400.),
                None,
                t,
                cx,
            ))
            .into_any_element(),
        _ => {
            let strike = b.kind == BlockKind::Task && b.checked;
            div()
                .flex_1()
                .min_w_0()
                .when(strike, |d| d.text_color(t.text_faint).line_through())
                .child(text_view(s, page, b, editing, size, weight, tone, t, cx))
                .into_any_element()
        }
    };
    let bid = id.clone();
    let label = b.text.chars().take(40).collect::<String>();
    let slash_here = s
        .library
        .slash
        .as_ref()
        .filter(|sl| sl.page == page && sl.block == id);
    let row = div()
        .id(SharedString::from(format!("blk-{id}")))
        .group(group.clone())
        .relative()
        .pt(px(top))
        .flex()
        .items_start()
        .w_full()
        // The handle and "+" in the margin, on hover.
        .child(
            div()
                .absolute()
                .left(px(-48.))
                .top(px(top + (line - 22.) / 2.))
                .w(px(44.))
                .flex()
                .justify_end()
                .gap(px(2.))
                .invisible()
                .group_hover(group.clone(), |d| d.visible())
                .child(
                    div()
                        .id(SharedString::from(format!("blk-add-{id}")))
                        .size(px(22.))
                        .rounded(RADIUS_SM)
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|d| d.bg(t.surface_hover))
                        .child(icon("plus", 14., t.text_faint))
                        .on_click({
                            let bid = bid.clone();
                            cx.listener(move |this, _, window, cx| {
                                this.add_block_after(page, &bid, BlockKind::Text, true, window, cx)
                            })
                        })
                        .test_support(),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("blk-grip-{id}")))
                        .size(px(22.))
                        .rounded(RADIUS_SM)
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_grab()
                        .hover(|d| d.bg(t.surface_hover))
                        .child(icon("grip", 14., t.text_faint))
                        .on_mouse_down(MouseButton::Left, {
                            let bid = bid.clone();
                            cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, window, cx| {
                                cx.stop_propagation();
                                this.open_block_menu(page, &bid, ev.position, window, cx)
                            })
                        })
                        .on_drag(
                            BlockDrag {
                                page,
                                block: bid.clone(),
                                label: label.clone(),
                            },
                            |d, _, _, cx| cx.new(|_| super::library::PageGhost(d.label.clone())),
                        )
                        .test_support(),
                ),
        )
        .when_some(prefix, |d, p| d.child(p))
        .child(content)
        .drag_over::<BlockDrag>(|d, _, _, _| {
            d.border_b_2()
                .border_color(gpui_kit::hsla(0.11, 0.6, 0.5, 1.))
        })
        .on_drop({
            let bid = bid.clone();
            cx.listener(move |this, d: &BlockDrag, _, cx| {
                if d.page == page {
                    let from = d.block.clone();
                    let to = bid.clone();
                    this.lib_change(page, |doc| doc.move_to(&from, Place::After(to)), cx);
                }
            })
        })
        .when_some(slash_here.cloned(), |d, sl| {
            d.child(popup_below_left(
                menu_in("lib-slash-in", div().child(slash_menu(s, &sl, t, cx))),
                px(line + top),
            ))
        });
    // A toggle's content, indented; hidden when folded.
    if b.kind == BlockKind::Toggle && !b.collapsed {
        return div()
            .flex()
            .flex_col()
            .child(row)
            .child(div().pl(px(24.)).child(if b.children.is_empty() {
                let bid = id.clone();
                div().child(
                    div()
                        .id(SharedString::from(format!("blk-empty-toggle-{id}")))
                        .h(px(LINE))
                        .flex()
                        .items_center()
                        .text_color(t.text_faint)
                        .cursor_text()
                        .child(tr("Empty toggle: click to write inside"))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.add_block_in(page, Place::FirstIn(bid.clone()), window, cx)
                        }))
                        .test_support(),
                )
            } else {
                list(s, page, space, &b.children, depth + 1, t, cx)
            }))
            .into_any_element();
    }
    row.into_any_element()
}

pub fn tone_color(t: &Tokens, tone: &str) -> gpui_kit::Hsla {
    match tone {
        "ok" => t.success_text,
        "warn" => t.warning_text,
        "danger" => t.danger_text,
        "set" => t.set_text,
        "auto" => t.auto_text,
        _ => t.accent_text,
    }
}

/// A block's text: the box when typed in, the text with its marks otherwise.
#[allow(clippy::too_many_arguments)]
fn text_view(
    s: &Session,
    page: PageId,
    b: &Block,
    editing: bool,
    size: f32,
    weight: FontWeight,
    color: Option<gpui_kit::Hsla>,
    t: &Tokens,
    cx: &mut Context<CleisApp>,
) -> AnyElement {
    let line = (size * 1.5_f32)
        .round()
        .max(if size < 14. { 20. } else { LINE });
    if editing && let Some(e) = &s.library.editing {
        return div()
            .id("blk-editing")
            .w_full()
            .text_size(px(size))
            .line_height(px(line))
            .font_weight(weight)
            .when_some(color, |d, c| d.text_color(c))
            .capture_action(cx.listener(|this, _: &Backspace, window, cx| {
                if this.block_backspace(window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveUp, window, cx| {
                if this.block_arrow(false, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, window, cx| {
                if this.block_arrow(true, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Indent, window, cx| {
                cx.stop_propagation();
                this.block_indent(false, window, cx);
            }))
            .capture_action(cx.listener(|this, _: &IndentInline, window, cx| {
                cx.stop_propagation();
                this.block_indent(false, window, cx);
            }))
            .capture_action(cx.listener(|this, _: &Outdent, window, cx| {
                cx.stop_propagation();
                this.block_indent(true, window, cx);
            }))
            .capture_action(cx.listener(|this, _: &OutdentInline, window, cx| {
                cx.stop_propagation();
                this.block_indent(true, window, cx);
            }))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                cx.stop_propagation();
                this.block_escape(window, cx);
            }))
            .capture_action(cx.listener(|this, _: &Undo, window, cx| {
                cx.stop_propagation();
                this.block_undo(false, window, cx);
            }))
            .capture_action(cx.listener(|this, _: &Redo, window, cx| {
                cx.stop_propagation();
                this.block_undo(true, window, cx);
            }))
            .on_key_down(
                cx.listener(|this, ev: &gpui_kit::KeyDownEvent, window, cx| {
                    if this.block_shortcut(&ev.keystroke, window, cx) {
                        cx.stop_propagation();
                    }
                }),
            )
            .child(Textarea::new(&e.input).appearance(false))
            .into_any_element();
    }
    let parsed = cleis_core::inline::parse(&b.text);
    let id = b.id.clone();
    if parsed.text.is_empty() {
        let placeholder = match b.kind {
            BlockKind::H1 => tr("Heading 1"),
            BlockKind::H2 => tr("Heading 2"),
            BlockKind::H3 => tr("Heading 3"),
            BlockKind::Task => tr("To-do"),
            BlockKind::Bullet | BlockKind::Number => tr("List"),
            BlockKind::Toggle => tr("Toggle"),
            _ => "",
        };
        return div()
            .id(SharedString::from(format!("blk-text-{id}")))
            .w_full()
            .min_h(px(line))
            .text_size(px(size))
            .line_height(px(line))
            .font_weight(weight)
            .text_color(t.text_faint)
            .cursor_text()
            .child(placeholder)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.edit_block(page, &id, Some(0), window, cx)
            }))
            .test_support()
            .into_any_element();
    }
    let hl: Vec<(std::ops::Range<usize>, HighlightStyle)> = parsed
        .runs
        .iter()
        .filter(|r| r.style != Default::default() || r.link.is_some())
        .map(|r| {
            let mut h = HighlightStyle::default();
            if r.style.bold {
                h.font_weight = Some(W_STRONG);
            }
            if r.style.italic {
                h.font_style = Some(FontStyle::Italic);
            }
            if r.style.strike {
                h.strikethrough = Some(StrikethroughStyle {
                    thickness: px(1.),
                    color: None,
                });
            }
            if r.style.code {
                h.background_color = Some(t.surface_active);
                h.color = Some(t.warning_text);
            }
            if r.link.is_some() {
                h.color = Some(t.accent_text);
                h.underline = Some(gpui_kit::UnderlineStyle {
                    thickness: px(1.),
                    color: None,
                    wavy: false,
                });
            }
            (r.range.clone(), h)
        })
        .collect();
    let styled = StyledText::new(parsed.text.clone()).with_highlights(hl);
    let layout = styled.layout().clone();
    let links: Vec<(std::ops::Range<usize>, String)> = parsed
        .runs
        .iter()
        .filter_map(|r| r.link.clone().map(|l| (r.range.clone(), l)))
        .collect();
    div()
        .id(SharedString::from(format!("blk-text-{id}")))
        .w_full()
        .min_h(px(line))
        .text_size(px(size))
        .line_height(px(line))
        .font_weight(weight)
        .when_some(color, |d, c| d.text_color(c))
        .cursor_text()
        .child(styled)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, window, cx| {
                let shown = layout.index_for_position(ev.position).unwrap_or_else(|i| i);
                if let Some((_, url)) = links
                    .iter()
                    .find(|(r, _)| r.start <= shown && shown < r.end)
                {
                    cx.open_url(url);
                    return;
                }
                cx.stop_propagation();
                let at = parsed.source_offset(shown);
                this.edit_block(page, &id, Some(at), window, cx);
            }),
        )
        .test_support()
        .into_any_element()
}

fn tabs_block(
    s: &Session,
    page: PageId,
    space: cleis_core::SpaceId,
    b: &Block,
    depth: usize,
    t: &Tokens,
    cx: &mut Context<CleisApp>,
) -> Div {
    let shown = s
        .library
        .tabs
        .get(&b.id)
        .filter(|x| b.tabs.iter().any(|tab| &tab.id == *x))
        .cloned()
        .or_else(|| b.tabs.first().map(|x| x.id.clone()));
    let mut strip = div()
        .flex()
        .items_center()
        .gap(px(2.))
        .border_b_1()
        .border_color(t.line);
    for tab in &b.tabs {
        let on = shown.as_deref() == Some(tab.id.as_str());
        let tid = tab.id.clone();
        let bid = b.id.clone();
        let renaming = s
            .library
            .tab_rename
            .as_ref()
            .filter(|(p, x, _, _)| *p == page && *x == tab.id)
            .map(|(_, _, i, _)| i.clone());
        strip = strip.child(match renaming {
            Some(input) => div()
                .w(px(140.))
                .child(gpui_kit::component::input::Input::new(&input).id("tab-rename"))
                .into_any_element(),
            None => div()
                .id(SharedString::from(format!("blk-tab-{}", tab.id)))
                .h(px(32.))
                .px(px(12.))
                .flex()
                .items_center()
                .cursor_pointer()
                .border_b_2()
                .border_color(if on {
                    t.accent_text
                } else {
                    gpui_kit::transparent_black()
                })
                .text_color(if on { t.text } else { t.text_muted })
                .font_weight(if on { W_STRONG } else { W_MEDIUM })
                .hover(|d| d.text_color(t.text))
                .child(if tab.title.is_empty() {
                    tr("Untitled").to_owned()
                } else {
                    tab.title.clone()
                })
                .on_click(
                    cx.listener(move |this, ev: &gpui_kit::ClickEvent, window, cx| {
                        if ev.click_count() >= 2 {
                            this.start_tab_rename(page, &tid, window, cx);
                        } else {
                            this.select_tab(&bid, &tid, cx);
                        }
                    }),
                )
                .test_support()
                .into_any_element(),
        });
    }
    let bid = b.id.clone();
    strip = strip.child(
        div()
            .id(SharedString::from(format!("blk-tab-add-{}", b.id)))
            .size(px(24.))
            .rounded(RADIUS_SM)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|d| d.bg(t.surface_hover))
            .child(icon("plus", 12., t.text_muted))
            .on_click(cx.listener(move |this, _, _, cx| this.add_tab(page, &bid, cx)))
            .test_support(),
    );
    let body = shown
        .and_then(|sid| b.tabs.iter().find(|x| x.id == sid))
        .map(|tab| {
            let tid = tab.id.clone();
            if tab.children.is_empty() {
                div().child(
                    div()
                        .id(SharedString::from(format!("blk-tab-empty-{}", tab.id)))
                        .h(px(LINE + 8.))
                        .flex()
                        .items_center()
                        .text_color(t.text_faint)
                        .cursor_text()
                        .child(tr("Empty tab: click to write"))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.add_block_in(page, Place::InTab(tid.clone()), window, cx)
                        }))
                        .test_support(),
                )
            } else {
                list(s, page, space, &tab.children, depth + 1, t, cx)
            }
        })
        .unwrap_or_else(div);
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(8.))
        .py(px(4.))
        .child(strip)
        .child(body)
}

fn link_block(
    s: &Session,
    page: PageId,
    b: &Block,
    t: &Tokens,
    cx: &mut Context<CleisApp>,
) -> AnyElement {
    let target = b.target.as_deref().and_then(Target::parse);
    let (label, icon_name): (String, &str) = match target {
        Some(Target::Page(p)) => (title_of(&s.library, p), "file"),
        Some(Target::Task(k)) => (
            s.agenda
                .tasks
                .iter()
                .find(|x| x.id == k)
                .map(|x| x.title.clone())
                .unwrap_or_else(|| tr("Task removed").into()),
            "checkbox",
        ),
        Some(Target::Event(e)) => (
            s.agenda
                .events
                .iter()
                .find(|x| x.id == e)
                .map(|x| x.title.clone())
                .unwrap_or_else(|| tr("Event removed").into()),
            "calendar",
        ),
        Some(Target::Contact(c)) => (
            s.contacts
                .iter()
                .find(|x| x.id == c)
                .map(|x| x.display_name())
                .unwrap_or_else(|| tr("Contact removed").into()),
            "user",
        ),
        None => (tr("Choose what to link…").into(), "chain"),
    };
    let bid = b.id.clone();
    div()
        .id(SharedString::from(format!("blk-link-{}", b.id)))
        .h(px(LINE + 4.))
        .px(px(6.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(RADIUS_SM)
        .cursor_pointer()
        .hover(|d| d.bg(t.surface_hover))
        .child(match target {
            Some(Target::Page(p)) => s
                .library
                .nodes
                .get(&p)
                .map(|n| page_icon(t, n.meta.icon.as_deref(), n.meta.kind, 15.))
                .unwrap_or_else(|| icon("file", 15., t.text_muted).into_any_element()),
            _ => icon(icon_name, 15., t.text_muted).into_any_element(),
        })
        .child(div().text_color(t.accent_text).underline().child(label))
        .on_click(cx.listener(move |this, _, window, cx| match target {
            Some(tg) => this.follow(tg, window, cx),
            None => {
                if let Some(s) = this.session() {
                    s.library.slash = Some(Slash {
                        page,
                        block: bid.clone(),
                        mode: SlashMode::Link,
                        sel: 0,
                    });
                }
                this.edit_block(page, &bid, None, window, cx);
            }
        }))
        .test_support()
        .into_any_element()
}

/// The page's tasks, from the calendar (mockup Lib-Project).
fn tasks_block(s: &Session, page: PageId, t: &Tokens, cx: &mut Context<CleisApp>) -> Div {
    let mut tasks: Vec<&cleis_core::Task> = s
        .agenda
        .tasks
        .iter()
        .filter(|k| k.page == Some(page))
        .collect();
    tasks.sort_by_key(|k| (k.done.is_some(), k.day.unwrap_or(i64::MAX), k.created));
    let done = tasks.iter().filter(|k| k.done.is_some()).count();
    let mut rows = div().flex().flex_col();
    for (i, k) in tasks.iter().enumerate() {
        let kid = k.id;
        let who = k
            .assignees
            .first()
            .cloned()
            .or_else(|| k.author.map(cleis_core::work::Person::Member));
        rows = rows.child(
            div()
                .id(SharedString::from(format!("lib-task-{kid}")))
                .h(px(37.))
                .flex()
                .items_center()
                .gap(px(10.))
                .when(i > 0, |d| d.border_t_1().border_color(t.line))
                .child(
                    div()
                        .id(SharedString::from(format!("lib-task-check-{kid}")))
                        .cursor_pointer()
                        .child(super::library::check_box(t, k.done.is_some()))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.toggle_task(kid, cx)
                        }))
                        .test_support(),
                )
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .when(k.done.is_some(), |d| {
                            d.line_through().text_color(t.text_faint)
                        })
                        .child(k.title.clone()),
                )
                .when_some(who, |d, p| {
                    d.child(
                        div()
                            .w(px(150.))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(TEXT_SM)
                            .text_color(t.text_muted)
                            .child(super::agenda::tiny_face(s, t, &p))
                            .child(div().truncate().child(super::agenda::person_name(s, &p))),
                    )
                })
                .child(
                    div()
                        .w(px(110.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(TEXT_SM)
                        .text_color(t.text_muted)
                        .when_some(k.day, |d, day| {
                            d.child(icon("calendar", 12., t.text_faint))
                                .child(super::agenda::short_date(day))
                        }),
                )
                .child(
                    div()
                        .w(px(36.))
                        .flex()
                        .justify_end()
                        .text_size(TEXT_SM)
                        .text_color(t.text_muted)
                        .when_some(k.duration, |d, m| d.child(cleis_core::work::duration(m))),
                )
                .cursor_pointer()
                .hover(|d| d.bg(t.surface_hover))
                .on_click(cx.listener(move |this, _, window, cx| this.edit_task(kid, window, cx)))
                .test_support(),
        );
    }
    let adding = s
        .library
        .task_input
        .as_ref()
        .filter(|(p, _, _)| *p == page)
        .map(|(_, i, _)| i.clone());
    if let Some(input) = adding {
        rows = rows.child(
            div()
                .h(px(37.))
                .flex()
                .items_center()
                .gap(px(10.))
                .border_t_1()
                .border_color(t.line)
                .child(super::library::check_box(t, false))
                .child(
                    div().flex_1().child(
                        gpui_kit::component::input::Input::new(&input)
                            .id("lib-task-new")
                            .appearance(false),
                    ),
                ),
        );
    }
    div()
        .w_full()
        .flex()
        .flex_col()
        .pt(px(16.))
        .child(
            div()
                .h(px(32.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(17.))
                        .font_weight(W_STRONG)
                        .child(tr("Tasks")),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .text_size(TEXT_SM)
                        .text_color(t.text_muted)
                        .child(crate::trf!(
                            "{} of {} done · shown in the calendar",
                            done,
                            tasks.len()
                        )),
                )
                .child(
                    icon_button(
                        SharedString::from(format!("lib-task-add-{page}")),
                        t,
                        "plus",
                        true,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.start_page_task(page, window, cx)
                    }))
                    .test_support(),
                ),
        )
        .child(
            div()
                .border_t_1()
                .border_b_1()
                .border_color(t.line)
                .child(rows)
                .when(tasks.is_empty() && s.library.task_input.is_none(), |d| {
                    d.child(
                        div()
                            .h(px(37.))
                            .flex()
                            .items_center()
                            .text_color(t.text_faint)
                            .child(tr("No task yet")),
                    )
                }),
        )
}

/// The pages under this one (a project's notes).
fn pages_block(
    s: &Session,
    page: PageId,
    space: cleis_core::SpaceId,
    t: &Tokens,
    cx: &mut Context<CleisApp>,
) -> Div {
    let ui: &LibraryUi = &s.library;
    let kids = super::library::children(ui, space, Some(page));
    let mut rows = div().flex().flex_col();
    for k in kids {
        let Some(n) = ui.nodes.get(&k) else { continue };
        rows = rows.child(
            div()
                .id(SharedString::from(format!("lib-sub-{k}")))
                .h(px(34.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(RADIUS_SM)
                .cursor_pointer()
                .hover(|d| d.bg(t.surface_hover))
                .child(page_icon(t, n.meta.icon.as_deref(), n.meta.kind, 15.))
                .child(div().font_weight(W_MEDIUM).child(title_of(ui, k)))
                .child(
                    div()
                        .text_size(TEXT_SM)
                        .text_color(t.text_faint)
                        .child(super::library::ago(n.meta.updated)),
                )
                .on_click(cx.listener(move |this, _, window, cx| this.open_page(k, window, cx)))
                .test_support(),
        );
    }
    div()
        .w_full()
        .flex()
        .flex_col()
        .pt(px(16.))
        .child(
            div()
                .h(px(32.))
                .flex()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .text_size(px(17.))
                        .font_weight(W_STRONG)
                        .child(tr("Notes")),
                )
                .child(
                    icon_button(
                        SharedString::from(format!("lib-sub-add-{page}")),
                        t,
                        "plus",
                        true,
                    )
                    .tooltip(|window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(tr("New page")).build(window, cx)
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_new_page(
                            space,
                            Some(page),
                            cleis_core::templates::Template::MeetingNotes,
                            window,
                            cx,
                        )
                    }))
                    .test_support(),
                ),
        )
        .child(rows)
}

/// The "/" menu, under the block typed in.
fn slash_menu(s: &Session, sl: &Slash, t: &Tokens, cx: &mut Context<CleisApp>) -> impl IntoElement {
    let query = s
        .library
        .editing
        .as_ref()
        .map(|e| e.input.read(cx).value().to_string())
        .unwrap_or_default();
    let q = query.strip_prefix('/').unwrap_or(&query).to_owned();
    let mut m = menu_box(t)
        .w(px(320.))
        .max_h(px(360.))
        .id("lib-slash")
        .overflow_y_scroll();
    match sl.mode {
        SlashMode::Kinds => {
            let kinds = slash_kinds(&q);
            if kinds.is_empty() {
                m = m.child(
                    div()
                        .px(px(8.))
                        .py(px(6.))
                        .text_color(t.text_faint)
                        .child(tr("No block of that name")),
                );
            }
            let mut group = "";
            for (i, (k, name, ico)) in kinds.into_iter().enumerate() {
                let g = match k {
                    BlockKind::TableView | BlockKind::Tasks | BlockKind::Pages => tr("Views"),
                    BlockKind::Link => tr("Links"),
                    _ => tr("Text"),
                };
                if g != group {
                    group = g;
                    m = m.child(
                        div()
                            .px(px(8.))
                            .pt(px(6.))
                            .pb(px(2.))
                            .text_size(TEXT_XS)
                            .font_weight(W_STRONG)
                            .text_color(t.text_muted)
                            .child(g),
                    );
                }
                let page = sl.page;
                let block = sl.block.clone();
                m = m.child(
                    menu_item(format!("slash-{}", k.key()), t, Some(ico), name, false)
                        .when(i == sl.sel, |d| d.bg(t.surface_hover))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.choose_kind(page, &block, k, window, cx)
                        }))
                        .test_support(),
                );
            }
        }
        SlashMode::Link => {
            for (i, (tg, name, ico)) in link_targets(s, &query).into_iter().enumerate() {
                let page = sl.page;
                let block = sl.block.clone();
                m = m.child(
                    menu_item(format!("slash-link-{i}"), t, Some(ico), name, false)
                        .when(i == sl.sel, |d| d.bg(t.surface_hover))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.choose_link(page, &block, tg, window, cx)
                        }))
                        .test_support(),
                );
            }
        }
        SlashMode::Table => {
            let found = table_targets(s, &query);
            if found.is_empty() {
                m = m.child(
                    div()
                        .px(px(8.))
                        .py(px(6.))
                        .text_color(t.text_faint)
                        .child(tr("No table yet: make one from New page › Project Table")),
                );
            }
            for (i, (tb, name)) in found.into_iter().enumerate() {
                let page = sl.page;
                let block = sl.block.clone();
                m = m.child(
                    menu_item(format!("slash-table-{i}"), t, Some("table"), name, false)
                        .when(i == sl.sel, |d| d.bg(t.surface_hover))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.choose_table(page, &block, tb, window, cx)
                        }))
                        .test_support(),
                );
            }
        }
    }
    m.test_support()
}

/// The box adding a task to a page needs the window.
pub fn ensure_inputs(_app: &mut CleisApp, _window: &mut Window, _cx: &mut Context<CleisApp>) {}

/// Markdown shortcuts typed at the start of a block.
fn shortcut_kind(text: &str) -> Option<(BlockKind, usize)> {
    const SHORT: &[(&str, BlockKind)] = &[
        ("### ", BlockKind::H3),
        ("## ", BlockKind::H2),
        ("# ", BlockKind::H1),
        ("- ", BlockKind::Bullet),
        ("* ", BlockKind::Bullet),
        ("1. ", BlockKind::Number),
        ("[] ", BlockKind::Task),
        ("[ ] ", BlockKind::Task),
        ("> ", BlockKind::Toggle),
        ("\" ", BlockKind::Quote),
        ("```", BlockKind::Code),
        ("---", BlockKind::Divider),
    ];
    SHORT
        .iter()
        .find(|(p, _)| text.starts_with(p))
        .map(|(p, k)| (*k, p.len()))
}

impl CleisApp {
    /// Starts typing in a block, the cursor at `at` (bytes of its text; `None`: at the end).
    pub fn edit_block(
        &mut self,
        page: PageId,
        block: &str,
        at: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = self.session() else { return };
        let Some(b) = s.library.nodes.get(&page).and_then(|n| n.doc.block(block)) else {
            return;
        };
        if s.library
            .editing
            .as_ref()
            .is_some_and(|e| e.page == page && e.block == block)
        {
            if let Some(e) = &s.library.editing {
                let input = e.input.clone();
                let at = at.unwrap_or(b.text.len()).min(b.text.len());
                input.update(cx, |i, cx| {
                    i.set_selected_range(at..at, cx);
                    i.focus(window, cx);
                });
            }
            return;
        }
        s.library.slash = s
            .library
            .slash
            .take()
            .filter(|sl| sl.page == page && sl.block == block);
        let code = b.kind == BlockKind::Code;
        let placeholder = match b.kind {
            BlockKind::Text => tr("Type / for blocks"),
            BlockKind::H1 => tr("Heading 1"),
            BlockKind::H2 => tr("Heading 2"),
            BlockKind::H3 => tr("Heading 3"),
            BlockKind::Task => tr("To-do"),
            BlockKind::Toggle => tr("Toggle"),
            BlockKind::Bullet | BlockKind::Number => tr("List"),
            _ => "",
        };
        let text = b.text.clone();
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 4000)
                .submit_on_enter(!code)
                .placeholder(placeholder)
        });
        let at = at.unwrap_or(text.len()).min(text.len());
        input.update(cx, |i, cx| {
            i.set_value(text, window, cx);
            i.set_selected_range(at..at, cx);
            i.focus(window, cx);
        });
        let bid = block.to_owned();
        let sub = cx.subscribe_in(
            &input,
            window,
            move |this, input, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => {
                    let v = input.read(cx).value().to_string();
                    this.block_typed(page, &bid, v, window, cx);
                }
                InputEvent::PressEnter { secondary, .. } if !*secondary => {
                    this.block_enter(window, cx);
                }
                _ => {}
            },
        );
        if let Some(s) = self.session() {
            s.library.editing = Some(Editing {
                page,
                block: block.to_owned(),
                input,
                _subs: vec![sub],
            });
            s.library.table.cell = None;
        }
        cx.notify();
    }

    pub fn stop_editing(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.session() {
            s.library.editing = None;
            s.library.slash = None;
        }
        cx.notify();
    }

    fn editing_of(&mut self) -> Option<(PageId, String, gpui_kit::Entity<TextareaState>)> {
        let e = self.session()?.library.editing.as_ref()?;
        Some((e.page, e.block.clone(), e.input.clone()))
    }

    fn block_typed(
        &mut self,
        page: PageId,
        block: &str,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let kind = self
            .session()
            .and_then(|s| s.library.nodes.get(&page))
            .and_then(|n| n.doc.block(block))
            .map(|b| b.kind);
        // "/" at the start of a line opens the menu; what follows filters it.
        if let Some(s) = self.session() {
            let mode = s
                .library
                .slash
                .as_ref()
                .filter(|x| x.page == page && x.block == block)
                .map(|x| x.mode);
            match mode {
                Some(SlashMode::Kinds) if !text.starts_with('/') => s.library.slash = None,
                None if text.starts_with('/')
                    && !text.contains('\n')
                    && kind.is_some_and(|k| k.has_text() && k != BlockKind::Code) =>
                {
                    s.library.slash = Some(Slash {
                        page,
                        block: block.to_owned(),
                        mode: SlashMode::Kinds,
                        sel: 0,
                    });
                }
                Some(_) => {
                    if let Some(x) = s.library.slash.as_mut() {
                        x.sel = 0;
                    }
                }
                _ => {}
            }
        }
        // Markdown shortcuts change the kind of a plain line.
        if kind == Some(BlockKind::Text)
            && let Some((k, n)) = shortcut_kind(&text)
        {
            let rest = text[n..].to_owned();
            self.lib_change(
                page,
                |d| {
                    d.set_kind(block, k)?;
                    d.set_text(block, &rest)
                },
                cx,
            );
            if k == BlockKind::Divider {
                self.add_block_after(page, block, BlockKind::Text, true, window, cx);
            } else if let Some((_, _, input)) = self.editing_of() {
                input.update(cx, |i, cx| {
                    i.set_value(rest.clone(), window, cx);
                    i.set_selected_range(rest.len()..rest.len(), cx);
                });
                // The box is made again with its new kind's look.
                if let Some(s) = self.session() {
                    s.library.editing = None;
                }
                self.edit_block(page, block, Some(rest.len()), window, cx);
            }
            return;
        }
        let in_slash = self
            .session()
            .and_then(|s| s.library.slash.as_ref())
            .is_some_and(|x| x.mode != SlashMode::Kinds);
        if in_slash {
            // Picking a link or a table: the line is the search, not the text.
            cx.notify();
            return;
        }
        self.lib_change(page, |d| d.set_text(block, &text), cx);
    }

    /// Enter: picks in the "/" menu, or cuts the block at the cursor.
    fn block_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((page, block, input)) = self.editing_of() else {
            return;
        };
        if let Some(sl) = self.session().and_then(|s| s.library.slash.clone()) {
            let query = input.read(cx).value().to_string();
            match sl.mode {
                SlashMode::Kinds => {
                    let q = query.strip_prefix('/').unwrap_or(&query).to_owned();
                    if let Some((k, _, _)) = slash_kinds(&q).get(sl.sel) {
                        let k = *k;
                        self.choose_kind(page, &block, k, window, cx);
                        return;
                    }
                }
                SlashMode::Link => {
                    let hit = self
                        .session()
                        .map(|s| link_targets(s, &query))
                        .and_then(|v| v.get(sl.sel).map(|x| x.0));
                    if let Some(tg) = hit {
                        self.choose_link(page, &block, tg, window, cx);
                    }
                    return;
                }
                SlashMode::Table => {
                    let hit = self
                        .session()
                        .map(|s| table_targets(s, &query))
                        .and_then(|v| v.get(sl.sel).map(|x| x.0));
                    if let Some(tb) = hit {
                        self.choose_table(page, &block, tb, window, cx);
                    }
                    return;
                }
            }
        }
        let Some(b) = self
            .session()
            .and_then(|s| s.library.nodes.get(&page))
            .and_then(|n| n.doc.block(&block))
        else {
            return;
        };
        let (text, cur) = {
            let st = input.read(cx);
            (st.value().to_string(), st.selected_range())
        };
        // An empty list item ends the list.
        if text.is_empty() && b.kind.continues() {
            self.lib_change(page, |d| d.set_kind(&block, BlockKind::Text), cx);
            if let Some(s) = self.session() {
                s.library.editing = None;
            }
            self.edit_block(page, &block, Some(0), window, cx);
            return;
        }
        let (a, z) = (cur.start.min(text.len()), cur.end.min(text.len()));
        let before = text[..a].to_owned();
        let after = text[z..].to_owned();
        let kind = if b.kind.continues() {
            b.kind
        } else {
            BlockKind::Text
        };
        let mut nb = Block::new(kind, &after);
        if kind == BlockKind::Task {
            nb.checked = false;
        }
        let place = if b.kind == BlockKind::Toggle && !b.collapsed {
            Place::FirstIn(block.clone())
        } else {
            Place::After(block.clone())
        };
        let new_id = nb.id.clone();
        self.lib_change(
            page,
            |d| {
                d.set_text(&block, &before)?;
                d.insert(place, &nb)
            },
            cx,
        );
        if let Some(s) = self.session() {
            s.library.editing = None;
        }
        self.edit_block(page, &new_id, Some(0), window, cx);
    }

    /// Backspace at the very start: a list item becomes text; text joins the block above.
    fn block_backspace(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((page, block, input)) = self.editing_of() else {
            return false;
        };
        let (text, r) = {
            let st = input.read(cx);
            (st.value().to_string(), st.selected_range())
        };
        if r.start != 0 || r.end != 0 {
            return false;
        }
        let Some((b, blocks)) = self
            .session()
            .and_then(|s| s.library.nodes.get(&page))
            .and_then(|n| Some((n.doc.block(&block)?, n.blocks.clone())))
        else {
            return false;
        };
        if b.kind != BlockKind::Text {
            self.lib_change(page, |d| d.set_kind(&block, BlockKind::Text), cx);
            if let Some(s) = self.session() {
                s.library.editing = None;
            }
            self.edit_block(page, &block, Some(0), window, cx);
            return true;
        }
        let flat = flatten(&blocks);
        let at = flat.iter().position(|x| x.id == block);
        let prev = at
            .and_then(|i| flat[..i].iter().rev().find(|x| x.kind.has_text()))
            .cloned();
        let Some(prev) = prev else {
            // The first block: an empty one goes, the title takes the keyboard.
            return false;
        };
        let join = prev.text.len();
        let merged = format!("{}{}", prev.text, text);
        self.lib_change(
            page,
            |d| {
                d.set_text(&prev.id, &merged)?;
                d.remove(&block)
            },
            cx,
        );
        if let Some(s) = self.session() {
            s.library.editing = None;
        }
        self.edit_block(page, &prev.id, Some(join), window, cx);
        true
    }

    /// ↑ on the first line, ↓ on the last: the block above or below (or the "/" menu).
    fn block_arrow(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((page, block, input)) = self.editing_of() else {
            return false;
        };
        if let Some(s) = self.session()
            && let Some(sl) = s.library.slash.as_mut()
        {
            if down {
                sl.sel += 1;
            } else {
                sl.sel = sl.sel.saturating_sub(1);
            }
            cx.notify();
            return true;
        }
        let edge = {
            let st = input.read(cx);
            let text = st.value().to_string();
            let cur = st.cursor();
            match (st.cursor_layout(), st.text_bounds()) {
                (Some((c, lh)), Some(tb)) => {
                    if down {
                        tb.bottom() - c.bottom() < lh / 2.
                    } else {
                        c.top() - tb.top() < lh / 2.
                    }
                }
                _ => {
                    if down {
                        !text[cur.min(text.len())..].contains('\n')
                    } else {
                        !text[..cur.min(text.len())].contains('\n')
                    }
                }
            }
        };
        if !edge {
            return false;
        }
        let Some(n) = self.session().and_then(|s| s.library.nodes.get(&page)) else {
            return false;
        };
        let flat = flatten(&n.blocks);
        let Some(i) = flat.iter().position(|x| x.id == block) else {
            return false;
        };
        let next = if down {
            flat[i + 1..].iter().find(|x| x.kind.has_text())
        } else {
            flat[..i].iter().rev().find(|x| x.kind.has_text())
        }
        .map(|x| (x.id.clone(), x.text.len()));
        match next {
            Some((id, len)) => {
                self.edit_block(page, &id, Some(if down { 0 } else { len }), window, cx);
                true
            }
            None if !down => {
                // Above the first block: the title.
                if let Some((_, t, _)) = self.session().and_then(|s| s.library.title.as_ref()) {
                    let t = t.clone();
                    t.update(cx, |i, cx| i.focus(window, cx));
                    self.stop_editing(cx);
                    return true;
                }
                false
            }
            None => false,
        }
    }

    fn block_indent(&mut self, out: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((page, block, input)) = self.editing_of() else {
            return;
        };
        let cur = input.read(cx).cursor();
        let moved = self.lib_change(page, |d| d.indent(&block, out), cx);
        if moved == Some(true) {
            if let Some(s) = self.session() {
                s.library.editing = None;
            }
            self.edit_block(page, &block, Some(cur), window, cx);
        }
    }

    fn block_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let had_menu = self
            .session()
            .is_some_and(|s| s.library.slash.take().is_some());
        if !had_menu {
            self.stop_editing(cx);
            if let Some(s) = self.session() {
                let f = s.main_focus.clone();
                window.focus(&f, cx);
            }
        }
        cx.notify();
    }

    fn block_undo(&mut self, redo: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((page, block, _)) = self.editing_of() else {
            return;
        };
        if self.lib_undo(redo, cx) {
            let exists = self
                .session()
                .and_then(|s| s.library.nodes.get(&page))
                .and_then(|n| n.doc.block(&block))
                .is_some();
            if !exists {
                self.stop_editing(cx);
                let _ = window;
            }
        }
    }

    /// Ctrl+B, Ctrl+I, Ctrl+E (code), Ctrl+Shift+X (struck) on the selection.
    fn block_shortcut(
        &mut self,
        k: &gpui_kit::Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let m = &k.modifiers;
        let cmd = if cfg!(target_os = "macos") {
            m.platform
        } else {
            m.control
        };
        if !cmd || m.alt {
            return false;
        }
        let mark = match (k.key.as_str(), m.shift) {
            ("b", false) => "**",
            ("i", false) => "*",
            ("e", false) => "`",
            ("x", true) => "~~",
            _ => return false,
        };
        let Some((page, block, input)) = self.editing_of() else {
            return false;
        };
        let (text, r) = {
            let st = input.read(cx);
            (st.value().to_string(), st.selected_range())
        };
        let (new, range) = cleis_core::inline::toggle_mark(&text, r, mark);
        input.update(cx, |i, cx| {
            i.set_value(new.clone(), window, cx);
            i.set_selected_range(range, cx);
        });
        self.lib_change(page, |d| d.set_text(&block, &new), cx);
        true
    }

    /// The kind picked in the "/" menu.
    pub fn choose_kind(
        &mut self,
        page: PageId,
        block: &str,
        k: BlockKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(s) = self.session() {
            s.library.slash = None;
        }
        match k {
            BlockKind::Link | BlockKind::TableView => {
                self.lib_change(
                    page,
                    |d| {
                        d.set_text(block, "")?;
                        d.set_kind(block, k)
                    },
                    cx,
                );
                if let Some(s) = self.session() {
                    s.library.slash = Some(Slash {
                        page,
                        block: block.to_owned(),
                        mode: if k == BlockKind::Link {
                            SlashMode::Link
                        } else {
                            SlashMode::Table
                        },
                        sel: 0,
                    });
                }
                if let Some((_, _, input)) = self.editing_of() {
                    input.update(cx, |i, cx| {
                        i.set_value("", window, cx);
                        i.set_placeholder(tr("Search"), window, cx);
                    });
                }
            }
            BlockKind::Divider | BlockKind::Tabs | BlockKind::Tasks | BlockKind::Pages => {
                self.lib_change(
                    page,
                    |d| {
                        d.set_text(block, "")?;
                        d.set_kind(block, k)
                    },
                    cx,
                );
                self.add_block_after(page, block, BlockKind::Text, true, window, cx);
            }
            _ => {
                self.lib_change(
                    page,
                    |d| {
                        d.set_text(block, "")?;
                        d.set_kind(block, k)
                    },
                    cx,
                );
                if let Some(s) = self.session() {
                    s.library.editing = None;
                }
                self.edit_block(page, block, Some(0), window, cx);
            }
        }
    }

    fn choose_link(
        &mut self,
        page: PageId,
        block: &str,
        tg: Target,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = tg.key();
        self.lib_change(
            page,
            |d| {
                d.set_kind(block, BlockKind::Link)?;
                d.set_target(block, Some(&key))
            },
            cx,
        );
        if let Some(s) = self.session() {
            s.library.slash = None;
            s.library.editing = None;
        }
        self.add_block_after(page, block, BlockKind::Text, true, window, cx);
    }

    fn choose_table(
        &mut self,
        page: PageId,
        block: &str,
        table: PageId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = Target::Page(table).key();
        let view = self
            .session()
            .and_then(|s| s.library.nodes.get(&table))
            .and_then(|n| n.views.first().map(|v| v.id.clone()));
        self.lib_change(
            page,
            |d| {
                d.set_kind(block, BlockKind::TableView)?;
                d.set_target(block, Some(&key))?;
                d.set_view(block, view.as_deref())
            },
            cx,
        );
        if let Some(s) = self.session() {
            s.library.slash = None;
            s.library.editing = None;
        }
        self.add_block_after(page, block, BlockKind::Text, true, window, cx);
    }

    /// Opens what a link points at.
    pub fn follow(&mut self, tg: Target, window: &mut Window, cx: &mut Context<Self>) {
        match tg {
            Target::Page(p) => self.open_page(p, window, cx),
            Target::Task(k) => self.edit_task(k, window, cx),
            Target::Event(e) => self.edit_event(e, window, cx),
            Target::Contact(c) => {
                if let Some(s) = self.session() {
                    s.tab = crate::app::Tab::Contacts;
                    s.selected_contact = Some(c);
                }
                cx.notify();
            }
        }
    }

    /// A new block after `after`, typed in at once.
    pub fn add_block_after(
        &mut self,
        page: PageId,
        after: &str,
        kind: BlockKind,
        edit: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let b = Block::new(kind, "");
        let id = b.id.clone();
        let after = after.to_owned();
        if self
            .lib_change(page, |d| d.insert(Place::After(after), &b), cx)
            .is_some()
            && edit
        {
            if let Some(s) = self.session() {
                s.library.editing = None;
            }
            self.edit_block(page, &id, Some(0), window, cx);
        }
    }

    pub fn add_block_in(
        &mut self,
        page: PageId,
        place: Place,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let b = Block::new(BlockKind::Text, "");
        let id = b.id.clone();
        if self.lib_change(page, |d| d.insert(place, &b), cx).is_some() {
            self.edit_block(page, &id, Some(0), window, cx);
        }
    }

    /// The first block of a page takes the keyboard (made when there is none).
    pub fn focus_first_block(&mut self, page: PageId, window: &mut Window, cx: &mut Context<Self>) {
        let first = self
            .session()
            .and_then(|s| s.library.nodes.get(&page))
            .and_then(|n| {
                flatten(&n.blocks)
                    .into_iter()
                    .find(|b| b.kind.has_text())
                    .map(|b| b.id.clone())
            });
        match first {
            Some(b) => self.edit_block(page, &b, Some(0), window, cx),
            None => self.add_block_in(page, Place::End, window, cx),
        }
    }

    /// A click below the last block: types in it if it is empty text, else in a new one.
    pub fn type_at_end(&mut self, page: PageId, window: &mut Window, cx: &mut Context<Self>) {
        let last = self
            .session()
            .and_then(|s| s.library.nodes.get(&page))
            .and_then(|n| n.blocks.last().cloned());
        match last {
            Some(b) if b.kind == BlockKind::Text && b.text.is_empty() => {
                self.edit_block(page, &b.id, Some(0), window, cx)
            }
            _ => self.add_block_in(page, Place::End, window, cx),
        }
    }

    pub fn toggle_block_check(&mut self, page: PageId, block: &str, cx: &mut Context<Self>) {
        let Some(b) = self
            .session()
            .and_then(|s| s.library.nodes.get(&page))
            .and_then(|n| n.doc.block(block))
        else {
            return;
        };
        let on = !b.checked;
        self.lib_change(page, |d| d.set_checked(block, on), cx);
        // A box tied to a task of the calendar ticks it too.
        if let Some(k) = cleis_core::library::task_target(&b) {
            let done = self
                .session()
                .and_then(|s| s.agenda.tasks.iter().find(|x| x.id == k))
                .map(|x| x.done.is_some());
            if done.is_some_and(|d| d != on) {
                self.toggle_task(k, cx);
            }
        }
    }

    pub fn toggle_block_fold(&mut self, page: PageId, block: &str, cx: &mut Context<Self>) {
        let Some(b) = self
            .session()
            .and_then(|s| s.library.nodes.get(&page))
            .and_then(|n| n.doc.block(block))
        else {
            return;
        };
        self.lib_change(page, |d| d.set_collapsed(block, !b.collapsed), cx);
    }

    pub fn select_tab(&mut self, block: &str, tab: &str, cx: &mut Context<Self>) {
        if let Some(s) = self.session() {
            s.library.tabs.insert(block.to_owned(), tab.to_owned());
        }
        cx.notify();
    }

    pub fn add_tab(&mut self, page: PageId, block: &str, cx: &mut Context<Self>) {
        let name = tr("New tab");
        if let Some(id) = self.lib_change(page, |d| d.add_tab(block, name), cx) {
            self.select_tab(block, &id, cx);
        }
    }

    pub fn start_tab_rename(
        &mut self,
        page: PageId,
        tab: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = self
            .session()
            .and_then(|s| s.library.nodes.get(&page))
            .and_then(|n| {
                flatten(&n.blocks)
                    .iter()
                    .flat_map(|b| b.tabs.iter())
                    .find(|x| x.id == tab)
                    .map(|x| x.title.clone())
            })
            .unwrap_or_default();
        let st = cx.new(|cx| InputState::new(window, cx));
        st.update(cx, |i, cx| {
            i.set_value(title.clone(), window, cx);
            i.set_selected_range(0..title.len(), cx);
            i.focus(window, cx);
        });
        let tid = tab.to_owned();
        let sub = cx.subscribe_in(&st, window, move |this, input, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                let v = input.read(cx).value().trim().to_string();
                if let Some(s) = this.session() {
                    s.library.tab_rename = None;
                }
                if v.is_empty() {
                    this.lib_change(page, |d| d.remove_tab(&tid), cx);
                } else {
                    this.lib_change(page, |d| d.rename_tab(&tid, &v), cx);
                }
            }
        });
        if let Some(s) = self.session() {
            s.library.tab_rename = Some((page, tab.to_owned(), st, sub));
        }
        cx.notify();
    }

    pub fn open_block_menu(
        &mut self,
        page: PageId,
        block: &str,
        at: gpui_kit::Point<gpui_kit::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(s) = self.session() {
            s.library.block_menu = Some(block.to_owned());
            s.library.editing = None;
            s.library.slash = None;
        }
        self.open_ctx(super::ctx::CtxTarget::Block(page), at, window, cx);
    }

    /// A block's menu: its kind, its colour, a copy, removed.
    pub fn block_turn_into(&mut self, page: PageId, k: BlockKind, cx: &mut Context<Self>) {
        let Some(b) = self.session().and_then(|s| s.library.block_menu.clone()) else {
            return;
        };
        self.lib_change(page, |d| d.set_kind(&b, k), cx);
        if let Some(s) = self.session() {
            s.ctx = None;
        }
    }

    pub fn block_tone(&mut self, page: PageId, tone: Option<&str>, cx: &mut Context<Self>) {
        let Some(b) = self.session().and_then(|s| s.library.block_menu.clone()) else {
            return;
        };
        self.lib_change(page, |d| d.set_color(&b, tone), cx);
        if let Some(s) = self.session() {
            s.ctx = None;
        }
    }

    pub fn block_duplicate(&mut self, page: PageId, cx: &mut Context<Self>) {
        let Some(id) = self.session().and_then(|s| s.library.block_menu.clone()) else {
            return;
        };
        self.lib_change(
            page,
            |d| {
                let Some(mut b) = d.block(&id) else {
                    return Ok(());
                };
                fn fresh(b: &mut Block) {
                    b.id = cleis_core::library::new_id();
                    for c in &mut b.children {
                        fresh(c);
                    }
                    for t in &mut b.tabs {
                        t.id = cleis_core::library::new_id();
                        for c in &mut t.children {
                            fresh(c);
                        }
                    }
                }
                fresh(&mut b);
                d.insert(Place::After(id.clone()), &b).map(|_| ())
            },
            cx,
        );
        if let Some(s) = self.session() {
            s.ctx = None;
        }
    }

    pub fn block_remove(&mut self, page: PageId, cx: &mut Context<Self>) {
        let Some(id) = self.session().and_then(|s| s.library.block_menu.take()) else {
            return;
        };
        self.lib_change(page, |d| d.remove(&id), cx);
        if let Some(s) = self.session() {
            s.ctx = None;
        }
    }

    pub fn block_nudge(&mut self, page: PageId, down: bool, cx: &mut Context<Self>) {
        let Some(id) = self.session().and_then(|s| s.library.block_menu.clone()) else {
            return;
        };
        self.lib_change(page, |d| d.nudge(&id, down), cx);
        if let Some(s) = self.session() {
            s.ctx = None;
        }
    }

    /// A task box becomes a task of the calendar, tied to the page (ticking one ticks the other).
    pub fn block_to_task(&mut self, page: PageId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.session().and_then(|s| s.library.block_menu.clone()) else {
            return;
        };
        let Some(b) = self
            .session()
            .and_then(|s| s.library.nodes.get(&page))
            .and_then(|n| n.doc.block(&id))
        else {
            return;
        };
        let title = cleis_core::inline::parse(&b.text).text;
        let Some(k) = self.new_page_task(page, &title, cx) else {
            return;
        };
        let key = format!("task:{k}");
        self.lib_change(page, |d| d.set_target(&id, Some(&key)), cx);
        if let Some(s) = self.session() {
            s.ctx = None;
        }
        self.edit_task(k, window, cx);
    }

    /// A task of the calendar belonging to `page`: in the organization's calendar for a page of
    /// an organization, in the vault otherwise; for me.
    pub fn new_page_task(
        &mut self,
        page: PageId,
        title: &str,
        cx: &mut Context<Self>,
    ) -> Option<TaskId> {
        let space = self.session()?.library.nodes.get(&page)?.space;
        let org = self
            .session()
            .and_then(|s| s.org_of(space).map(|o| o.m.key()));
        let task_space = match org {
            Some(k) => self.ensure_calendar(&k, cx)?,
            None => self.session()?.vault.home_space(),
        };
        let s = self.session()?;
        let me = super::library::me(s, space);
        let k = cleis_core::Task {
            space: task_space,
            title: title.trim().to_owned(),
            page: Some(page),
            author: me,
            assignees: me
                .map(|m| vec![cleis_core::work::Person::Member(m)])
                .unwrap_or_default(),
            ..Default::default()
        };
        let id = k.id;
        if let Err(e) = s.vault.put_task(&k) {
            s.toast = Some(crate::trf!("Not saved: {}", e).into());
            return None;
        }
        s.agenda.tasks.push(k);
        self.remember(vec![], vec![id]);
        cx.notify();
        Some(id)
    }

    pub fn start_page_task(&mut self, page: PageId, window: &mut Window, cx: &mut Context<Self>) {
        let st = cx.new(|cx| InputState::new(window, cx).placeholder(tr("New task")));
        st.update(cx, |i, cx| i.focus(window, cx));
        let sub = cx.subscribe_in(
            &st,
            window,
            move |this, input, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { .. } => {
                    let v = input.read(cx).value().trim().to_string();
                    if !v.is_empty() {
                        this.new_page_task(page, &v, cx);
                        input.update(cx, |i, cx| i.set_value("", window, cx));
                    } else if let Some(s) = this.session() {
                        s.library.task_input = None;
                    }
                    cx.notify();
                }
                InputEvent::Blur => {
                    if input.read(cx).value().trim().is_empty()
                        && let Some(s) = this.session()
                    {
                        s.library.task_input = None;
                        cx.notify();
                    }
                }
                _ => {}
            },
        );
        if let Some(s) = self.session() {
            s.library.task_input = Some((page, st, sub));
        }
        cx.notify();
    }

    /// An empty page filled from a template.
    pub fn fill_from_template(
        &mut self,
        page: PageId,
        tpl: cleis_core::templates::Template,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let src = cleis_core::templates::build(tpl, PageId::new(), "", None, None, &|x| {
            crate::i18n::tr_dynamic(x)
        });
        self.fill_from_doc(page, &src, window, cx);
    }

    pub fn fill_from_own(
        &mut self,
        page: PageId,
        own: PageId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(src) = self
            .session()
            .and_then(|s| s.library.nodes.get(&own))
            .map(|n| n.doc.clone())
        else {
            return;
        };
        self.fill_from_doc(page, &src, window, cx);
    }

    fn fill_from_doc(
        &mut self,
        page: PageId,
        src: &cleis_core::library::PageDoc,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let blocks = src.blocks();
        let icon = src.meta_info().icon;
        self.lib_change(
            page,
            |d| {
                for b in &blocks {
                    d.insert(Place::End, b)?;
                }
                if d.meta_info().icon.is_none() && icon.is_some() {
                    d.set_icon(icon.as_deref())?;
                }
                Ok(())
            },
            cx,
        );
        self.focus_first_block(page, window, cx);
    }
}

/// Every block of a list, those inside toggles and tabs included, in reading order.
pub fn flatten(items: &[Block]) -> Vec<&Block> {
    let mut v = vec![];
    for b in items {
        v.push(b);
        if !b.collapsed {
            v.extend(flatten(&b.children));
        }
        for t in &b.tabs {
            v.extend(flatten(&t.children));
        }
    }
    v
}
