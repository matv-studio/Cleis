//! Pieces the phone's screens share: a group of rows, a row with its value on the right, a field
//! with its label above, a switch, the bar of a page and its title, a line of a menu.

use crate::app::{MobileApp, icon, round_button};
use crate::theme::*;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, SharedString, Stateful, TestSupportExt, div, px};

/// A rounded group of rows (the charter's card).
pub fn group(t: &Tokens) -> Div {
    div()
        .mx(px(14.))
        .mt(px(12.))
        .rounded(RADIUS)
        .bg(t.surface)
        .border_1()
        .border_color(t.line)
        .flex()
        .flex_col()
        .overflow_hidden()
}

/// A row: its label on the left, its value on the right.
pub fn row(id: &str, label: &str, value: impl IntoElement, t: &Tokens) -> Stateful<Div> {
    let label = &*crate::i18n::tr_owned(label);
    div()
        .id(SharedString::from(id.to_owned()))
        .min_h(px(50.))
        .px(px(14.))
        .flex()
        .items_center()
        .gap(px(10.))
        .border_b_1()
        .border_color(t.line)
        .child(div().flex_none().child(label.to_owned()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .justify_end()
                .items_center()
                .gap(px(6.))
                .text_color(t.muted)
                .child(value),
        )
}

/// A row of a menu or of More: an icon, its name, a value, a chevron when it opens something.
pub fn line(
    id: &str,
    icon_name: &str,
    label: &str,
    value: Option<String>,
    chevron: bool,
    t: &Tokens,
) -> Stateful<Div> {
    let label = &*crate::i18n::tr_owned(label);
    div()
        .id(SharedString::from(id.to_owned()))
        .h(px(50.))
        .px(px(14.))
        .flex()
        .items_center()
        .gap(px(10.))
        .border_b_1()
        .border_color(t.line)
        .cursor_pointer()
        .active(|d| d.bg(t.hover))
        .child(icon(icon_name, 16., t.text))
        .child(div().flex_1().min_w_0().truncate().child(label.to_owned()))
        .when_some(value, |d, v| {
            d.child(
                div()
                    .text_size(TEXT_SM)
                    .text_color(t.faint)
                    .truncate()
                    .child(v),
            )
        })
        .when(chevron, |d| d.child(icon("chevronR", 13., t.faint)))
}

/// A value and a chevron (the row opens a choice).
pub fn chosen(text: String, t: &Tokens) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .min_w_0()
        .child(div().truncate().child(text))
        .child(icon("chevronR", 12., t.faint))
}

/// A field: its label small above its value.
pub fn field(id: &str, label: &str, value: impl IntoElement, t: &Tokens) -> Stateful<Div> {
    let label = &*crate::i18n::tr_owned(label);
    div()
        .id(SharedString::from(id.to_owned()))
        .min_h(px(54.))
        .px(px(14.))
        .py(px(7.))
        .flex()
        .flex_col()
        .justify_center()
        .border_b_1()
        .border_color(t.line)
        .child(
            div()
                .text_size(TEXT_SM)
                .text_color(t.faint)
                .child(label.to_owned()),
        )
        .child(value)
}

/// A switch, on or off.
pub fn switch(id: &str, on: bool, t: &Tokens) -> Stateful<Div> {
    div()
        .id(SharedString::from(id.to_owned()))
        .w(px(44.))
        .h(px(26.))
        .flex_none()
        .rounded(px(13.))
        .p(px(3.))
        .bg(if on { t.accent } else { t.line_strong })
        .flex()
        .when(on, |d| d.justify_end())
        .cursor_pointer()
        .child(div().size(px(20.)).rounded(px(10.)).bg(gpui_kit::white()))
}

/// The title of a group (small capitals above it).
pub fn section(title: &str, t: &Tokens) -> Div {
    let title = &*crate::i18n::tr_owned(title);
    div()
        .px(px(18.))
        .pt(px(18.))
        .pb(px(2.))
        .text_size(TEXT_SM)
        .text_color(t.faint)
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .child(title.to_uppercase())
}

/// A page's title, large.
pub fn title(text: &str, t: &Tokens) -> Div {
    let text = &*crate::i18n::tr_owned(text);
    div()
        .px(px(18.))
        .pb(px(10.))
        .text_size(px(24.))
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(t.text)
        .child(text.to_owned())
}

/// The bar of a page: back (with where it goes back to), and something on the right.
pub fn back(
    id: &str,
    to: &str,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
    on_back: impl Fn(&mut MobileApp, &mut Context<MobileApp>) + 'static,
) -> Stateful<Div> {
    let to = &*crate::i18n::tr_owned(to);
    div()
        .id(SharedString::from(format!("{id}-bar")))
        .h(px(48.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(2.))
        .child(
            round_button(id.to_owned(), "chevronL", t)
                .on_click(cx.listener(move |this, _, _, cx| on_back(this, cx)))
                .test_support(),
        )
        .child(div().flex_1().text_color(t.text).child(to.to_owned()))
}

/// A wide button at the bottom of a screen or a sheet.
pub fn wide(id: &str, label: &str, primary: bool, t: &Tokens) -> Stateful<Div> {
    let label = &*crate::i18n::tr_owned(label);
    div()
        .id(SharedString::from(id.to_owned()))
        .mx(px(14.))
        .h(px(48.))
        .rounded(RADIUS)
        .bg(if primary { t.accent } else { t.surface })
        .flex()
        .items_center()
        .justify_center()
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(if primary { gpui_kit::white() } else { t.text })
        .cursor_pointer()
        .active(|d| d.opacity(0.85))
        .child(label.to_owned())
}

/// The ring of a 2FA code: how much of its 30 seconds is left.
pub fn ring(t: &Tokens, fraction: f32) -> Div {
    let low = fraction < 0.25;
    div()
        .flex_none()
        .size(px(18.))
        .rounded_full()
        .border_2()
        .border_color(t.line_strong)
        .relative()
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .left(px(-2.))
                .bottom(px(-2.))
                .w(px(18.))
                .h(px(18. * fraction))
                .bg(if low { t.danger } else { t.accent })
                .opacity(0.9),
        )
}
