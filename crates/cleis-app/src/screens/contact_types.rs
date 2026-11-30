//! Contact types (D-159): the Types of the contacts' sidebar, the fields of a type in the
//! inspector with "Add a field", and the Type bar at the bottom of the inspector.

use super::contacts::{ContactFilter, ContactMenu};
use crate::app::{CleisApp, Session};
use crate::i18n::tr;
use crate::theme::*;
use crate::ui::*;
use cleis_core::ContactId;
use cleis_core::column::ColumnKind;
use cleis_core::contact::Contact;
use cleis_core::contact_type::{self, ContactType, PRESETS};
use gpui_kit::TestSupportExt;
use gpui_kit::component::Sizable;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, Entity, SharedString, Window, div, px};

/// A field being made from "Add a field" › a kind: its kind, its name box.
pub struct NewField {
    pub kind: ColumnKind,
    pub name: Entity<InputState>,
}

/// The kinds offered for a new field, with their names.
fn new_kinds() -> Vec<(ColumnKind, &'static str)> {
    vec![
        (ColumnKind::Text, "Text"),
        (ColumnKind::Number { decimals: 0 }, "Number"),
        (ColumnKind::Choice { options: vec![] }, "Choice"),
        (ColumnKind::Date, "Date"),
        (ColumnKind::Url, "Link"),
        (ColumnKind::Email, "Email"),
        (ColumnKind::Phone, "Phone"),
        (ColumnKind::Checkbox, "Checkbox"),
    ]
}

pub fn type_of<'a>(s: &'a Session, c: &Contact) -> Option<&'a ContactType> {
    c.ctype
        .as_deref()
        .and_then(|id| s.contact_types.iter().find(|t| t.id == id))
}

fn menu_head(t: &Tokens, label: impl Into<SharedString>) -> Div {
    div()
        .px(px(8.))
        .pt(px(6.))
        .pb(px(2.))
        .text_size(TEXT_XS)
        .font_weight(W_MEDIUM)
        .text_color(t.text_faint)
        .child(label.into())
}

fn menu_sep(t: &Tokens) -> Div {
    div().h(px(1.)).my(px(4.)).bg(t.line)
}

// ---------- the sidebar ----------

/// "Types": each type with its contacts, a click shows them (their fields as columns).
pub fn sidebar_types(
    s: &Session,
    t: &Tokens,
    cx: &mut Context<CleisApp>,
) -> Option<impl IntoElement> {
    let ui = &s.contacts_ui;
    let creating = ui.new_type.as_ref().filter(|_| ui.new_type_for.is_none());
    if s.contact_types.is_empty() && creating.is_none() {
        return None;
    }
    let mut d = div().flex().flex_col().gap(px(2.)).child(
        div()
            .flex()
            .items_center()
            .h(px(28.))
            .px(px(8.))
            .mt(px(8.))
            .text_size(TEXT_XS)
            .font_weight(W_MEDIUM)
            .text_color(t.text_muted)
            .child(div().flex_1().child(tr("Types")))
            .child(
                icon_button("ct-new-type", t, "plus", true)
                    .tooltip(tip(tr("New type")))
                    .on_click(
                        cx.listener(|this, _, window, cx| this.start_new_type(None, window, cx)),
                    )
                    .test_support(),
            ),
    );
    for ty in &s.contact_types {
        let n = s
            .contacts
            .iter()
            .filter(|c| c.ctype.as_deref() == Some(ty.id.as_str()))
            .count();
        let active = ui.filter == ContactFilter::Type(ty.id.clone());
        let fg = if active { t.accent_text } else { t.text_muted };
        let id = ty.id.clone();
        d = d.child(
            div()
                .id(SharedString::from(format!("ct-type-{}", ty.id)))
                .flex()
                .items_center()
                .gap(px(8.))
                .h(CONTROL_MD)
                .px(px(8.))
                .rounded(RADIUS_MD)
                .cursor_pointer()
                .text_color(fg)
                .when(active, |d| d.bg(t.accent_soft))
                .when(!active, |d| d.hover(|s| s.bg(t.surface_hover)))
                .child(icon(&ty.icon, 16., fg))
                .child(div().flex_1().min_w_0().truncate().child(ty.name.clone()))
                .child(
                    div()
                        .text_size(TEXT_SM)
                        .text_color(t.text_faint)
                        .child(n.to_string()),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(s) = this.session() {
                        s.contacts_ui.filter = ContactFilter::Type(id.clone());
                        s.contacts_ui.review = None;
                    }
                    cx.notify();
                }))
                .test_support(),
        );
    }
    if let Some(input) = creating {
        d = d.child(
            div()
                .pl(px(4.))
                .pr(px(4.))
                .child(Input::new(input).id("ct-new-type-name").small()),
        );
    }
    Some(d)
}

// ---------- the inspector ----------

/// The fields of the contact's type, under its name, then "Add a field".
pub fn type_fields(
    s: &Session,
    c: &Contact,
    fields: Vec<AnyElement>,
    t: &Tokens,
    cx: &mut Context<CleisApp>,
) -> Div {
    let ty = type_of(s, c);
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .when_some(ty, |d, ty| {
            d.child(
                div()
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(t.line)
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(TEXT_XS)
                    .font_weight(W_STRONG)
                    .text_color(t.text_muted)
                    .child(icon(&ty.icon, 13., t.text_muted))
                    .child(ty.name.clone()),
            )
        })
        .children(fields)
        .child(add_field(s, c, t, cx))
}

/// "+ Add a field" and its menu: the fields its model suggests, the fields of the other
/// types, a new field of any kind.
fn add_field(s: &Session, c: &Contact, t: &Tokens, cx: &mut Context<CleisApp>) -> Div {
    let ui = &s.contacts_ui;
    let open = ui.menu == Some(ContactMenu::AddField);
    let ty = type_of(s, c);
    let mut menu = menu_box(t).relative().w(px(260.));
    if let Some(nf) = ui.new_field.as_ref() {
        menu = menu.child(
            div()
                .p(px(4.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(icon(super::columns::kind_icon(&nf.kind), 14., t.text_muted))
                .child(
                    div()
                        .flex_1()
                        .child(Input::new(&nf.name).id("ct-field-name").small()),
                ),
        );
    } else {
        if let Some(ty) = ty {
            let sug = contact_type::suggestions(ty, &s.columns, &|x| crate::i18n::tr_dynamic(x));
            if !sug.is_empty() {
                menu = menu.child(menu_head(t, crate::trf!("Suggested for {}", ty.name)));
                for sg in sug {
                    let name = crate::i18n::tr_dynamic(sg.name);
                    let kind =
                        contact_type::translated(sg.kind.clone(), &|x| crate::i18n::tr_dynamic(x));
                    menu = menu.child(
                        menu_item(
                            format!("ct-sug-{}", sg.name),
                            t,
                            Some(super::columns::kind_icon(&sg.kind)),
                            name.clone(),
                            false,
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.add_type_field(&name, kind.clone(), window, cx)
                        }))
                        .test_support(),
                    );
                }
                menu = menu.child(menu_sep(t));
            }
        }
        // Fields of the other types, shared rather than made twice.
        let shown: Vec<_> = ty.map(|ty| ty.fields.clone()).unwrap_or_default();
        let others: Vec<_> = s
            .columns
            .iter()
            .filter(|col| {
                col.table == cleis_core::column::Table::Contacts
                    && !col.builtin
                    && !shown.contains(&col.id)
                    && contact_type::typed(&s.contact_types, &col.id)
            })
            .take(6)
            .cloned()
            .collect();
        if !others.is_empty() && ty.is_some() {
            menu = menu.child(menu_head(t, tr("Fields of other types")));
            for col in others {
                let (name, kind) = (col.name.clone(), col.kind.clone());
                menu = menu.child(
                    menu_item(
                        format!("ct-other-{}", col.id.0),
                        t,
                        Some(super::columns::kind_icon(&col.kind)),
                        col.name.clone(),
                        false,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.add_type_field(&name, kind.clone(), window, cx)
                    }))
                    .test_support(),
                );
            }
            menu = menu.child(menu_sep(t));
        }
        menu = menu.child(menu_head(t, tr("New field")));
        let mut kinds = div().grid().grid_cols(2);
        for (kind, name) in new_kinds() {
            kinds = kinds.child(
                menu_item(
                    format!("ct-kind-{name}"),
                    t,
                    Some(super::columns::kind_icon(&kind)),
                    tr(name),
                    false,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.start_new_field(kind.clone(), window, cx)
                }))
                .test_support(),
            );
        }
        menu = menu.child(kinds);
    }
    div()
        .relative()
        .flex()
        .child(
            button("ct-add-field", t, BtnKind::Ghost, true)
                .when(open, |b| b.bg(t.surface_hover))
                .text_color(t.text_muted)
                .child(icon("plus", 14., t.text_muted))
                .child(tr("Add a field"))
                .tooltip(tip(match ty {
                    Some(ty) => crate::trf!("Shown for every {}", ty.name),
                    None => tr("Shown for every contact without a type").to_owned(),
                }))
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(s) = this.session() {
                        s.contacts_ui.new_field = None;
                    }
                    this.toggle_contact_menu(ContactMenu::AddField, cx)
                }))
                .test_support(),
        )
        .when(open, |d| {
            d.child(popup_below_left(
                crate::ui::drop_in(menu.occlude()),
                CONTROL_SM,
            ))
        })
}

/// The bar at the bottom of the inspector: "Type" and the contact's type, to change it.
pub fn type_bar(s: &Session, c: &Contact, t: &Tokens, cx: &mut Context<CleisApp>) -> Div {
    let ui = &s.contacts_ui;
    let open = ui.menu == Some(ContactMenu::Type);
    let ty = type_of(s, c);
    let id = c.id;
    let mut menu = menu_box(t).relative().w(px(260.));
    let check = |on: bool| {
        div()
            .w(px(14.))
            .when(on, |d| d.child(icon("check", 14., t.accent_text)))
    };
    menu = menu.child(
        menu_item("ct-pick-default", t, Some("user"), tr("Default"), false)
            .child(div().flex_1())
            .child(check(ty.is_none()))
            .on_click(
                cx.listener(move |this, _, window, cx| this.set_contact_type(id, None, window, cx)),
            )
            .test_support(),
    );
    for x in &s.contact_types {
        let tid = x.id.clone();
        menu = menu.child(
            menu_item(
                format!("ct-pick-{}", x.id),
                t,
                Some(&x.icon),
                x.name.clone(),
                false,
            )
            .child(div().flex_1())
            .child(check(ty.is_some_and(|y| y.id == x.id)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.set_contact_type(id, Some(tid.clone()), window, cx)
            }))
            .test_support(),
        );
    }
    let models: Vec<_> = PRESETS
        .iter()
        .filter(|p| {
            !s.contact_types
                .iter()
                .any(|x| x.preset.as_deref() == Some(p.key))
        })
        .collect();
    menu = menu.child(menu_sep(t));
    match ui.new_type.as_ref().filter(|_| ui.new_type_for == Some(id)) {
        Some(input) => {
            menu = menu.child(
                div()
                    .p(px(4.))
                    .child(Input::new(input).id("ct-type-name").small()),
            );
        }
        None => {
            if !models.is_empty() {
                menu = menu.child(menu_head(t, tr("New type from a model")));
                for p in models {
                    let key = p.key;
                    menu = menu.child(
                        menu_item(
                            format!("ct-model-{}", p.key),
                            t,
                            Some(p.icon),
                            tr(p.name),
                            false,
                        )
                        .child(div().flex_1())
                        .child(
                            div()
                                .text_size(TEXT_XS)
                                .text_color(t.text_faint)
                                .child(crate::trf!("{} fields", p.fields.len())),
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.type_from_model(id, key, window, cx)
                        }))
                        .test_support(),
                    );
                }
            }
            menu = menu.child(
                menu_item("ct-blank-type", t, Some("plus"), tr("New type…"), false)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.start_new_type(Some(id), window, cx)
                    }))
                    .test_support(),
            );
        }
    }
    div()
        .flex_none()
        .h(px(48.))
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(12.))
        .border_t_1()
        .border_color(t.line)
        .child(
            div()
                .w(px(56.))
                .text_size(TEXT_SM)
                .text_color(t.text_muted)
                .child(tr("Type")),
        )
        .child(
            div()
                .relative()
                .child(
                    div()
                        .id("ct-type")
                        .h(CONTROL_MD)
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .rounded(RADIUS_MD)
                        .border_1()
                        .border_color(if open { t.accent_text } else { t.line_strong })
                        .bg(t.bg)
                        .cursor_pointer()
                        .hover(|d| d.bg(t.surface_hover))
                        .child(icon(
                            ty.map_or("user", |x| x.icon.as_str()),
                            14.,
                            if ty.is_some() {
                                t.accent_text
                            } else {
                                t.text_muted
                            },
                        ))
                        .child(ty.map_or_else(|| tr("Default").to_owned(), |x| x.name.clone()))
                        .child(icon("chevron", 12., t.text_muted))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(s) = this.session() {
                                s.contacts_ui.new_type = None;
                                s.contacts_ui.new_type_for = None;
                            }
                            this.toggle_contact_menu(ContactMenu::Type, cx)
                        }))
                        .test_support(),
                )
                .when(open, |d| {
                    d.child(popup_below_left(
                        crate::ui::drop_in(menu.occlude()),
                        CONTROL_MD,
                    ))
                }),
        )
        .child(
            div()
                .flex_1()
                .text_size(TEXT_XS)
                .text_color(t.text_faint)
                .truncate()
                .child(match ty {
                    Some(x) => crate::trf!("{} fields", x.fields.len()),
                    None => String::new(),
                }),
        )
}

// ---------- actions ----------

impl CleisApp {
    fn save_contact_types(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        if let Err(e) = s.vault.set_contact_types(&s.contact_types) {
            s.toast = Some(crate::trf!("Not saved: {}", e).into());
        }
        // The inspector's boxes follow the fields.
        s.contacts_ui.editor = None;
        cx.notify();
    }

    /// The contact's type (`None`: Default).
    pub fn set_contact_type(
        &mut self,
        id: ContactId,
        ty: Option<String>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(s) = self.session() {
            s.contacts_ui.menu = None;
            s.contacts_ui.new_type = None;
            s.contacts_ui.new_type_for = None;
        }
        self.update_contact(
            id,
            move |c| {
                c.ctype = ty;
                None
            },
            cx,
        );
        if let Some(s) = self.session() {
            s.contacts_ui.editor = None;
        }
        cx.notify();
    }

    /// A type made from a model (its fields made or reused), given to the contact.
    pub fn type_from_model(
        &mut self,
        id: ContactId,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = self.session() else { return };
        let Some(p) = contact_type::preset(key) else {
            return;
        };
        let types = s.contact_types.clone();
        let ty = contact_type::new_type(
            &mut s.columns,
            &types,
            &crate::i18n::tr_dynamic(p.name),
            p.icon,
            Some(key),
            &|x| crate::i18n::tr_dynamic(x),
        );
        let tid = ty.id.clone();
        s.contact_types.push(ty);
        self.save_columns(cx);
        self.save_contact_types(cx);
        self.set_contact_type(id, Some(tid), window, cx);
    }

    /// The name box of a new type: in the sidebar, or in the Type menu of a contact.
    pub fn start_new_type(
        &mut self,
        contact: Option<ContactId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Type name")));
        let sub = cx.subscribe_in(
            &input,
            window,
            |this, input, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { .. } => {
                    let name = input.read(cx).value().trim().to_owned();
                    this.create_blank_type(&name, window, cx);
                }
                InputEvent::Blur => {
                    let in_menu = this
                        .session()
                        .is_some_and(|s| s.contacts_ui.new_type_for.is_some());
                    if !in_menu && let Some(s) = this.session() {
                        s.contacts_ui.new_type = None;
                        cx.notify();
                    }
                }
                _ => {}
            },
        );
        input.update(cx, |i, cx| i.focus(window, cx));
        if let Some(s) = self.session() {
            s.contacts_ui.new_type = Some(input);
            s.contacts_ui.new_type_for = contact;
            s.contacts_ui.subs.push(sub);
        }
        cx.notify();
    }

    fn create_blank_type(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let contact = s.contacts_ui.new_type_for.take();
        s.contacts_ui.new_type = None;
        if name.is_empty() {
            cx.notify();
            return;
        }
        let types = s.contact_types.clone();
        let ty = contact_type::new_type(&mut s.columns, &types, name, "user", None, &|x| {
            x.to_owned()
        });
        let tid = ty.id.clone();
        s.contact_types.push(ty);
        self.save_contact_types(cx);
        match contact {
            Some(c) => self.set_contact_type(c, Some(tid), window, cx),
            None => {
                if let Some(s) = self.session() {
                    s.contacts_ui.filter = ContactFilter::Type(tid);
                }
                cx.notify();
            }
        }
    }

    /// "Add a field" › a kind: the name box of the new field.
    pub fn start_new_field(
        &mut self,
        kind: ColumnKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Field name")));
        let k2 = kind.clone();
        let sub = cx.subscribe_in(
            &name,
            window,
            move |this, input, ev: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    let n = input.read(cx).value().trim().to_owned();
                    if !n.is_empty() {
                        this.add_type_field(&n, k2.clone(), window, cx);
                    }
                }
            },
        );
        name.update(cx, |i, cx| i.focus(window, cx));
        if let Some(s) = self.session() {
            s.contacts_ui.new_field = Some(NewField { kind, name });
            s.contacts_ui.subs.push(sub);
        }
        cx.notify();
    }

    /// A field added to the shown contact's type (made, or the one of that name reused); for a
    /// contact without a type, a field of every such contact.
    pub fn add_type_field(
        &mut self,
        name: &str,
        kind: ColumnKind,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = self.session() else { return };
        s.contacts_ui.menu = None;
        s.contacts_ui.new_field = None;
        let Some(cid) = s.contacts_ui.editor.as_ref().map(|e| e.contact) else {
            return;
        };
        let tid = s
            .contacts
            .iter()
            .find(|c| c.id == cid)
            .and_then(|c| c.ctype.clone());
        let types = s.contact_types.clone();
        let (col, own) = match contact_type::field_named(&mut s.columns, &types, name, kind) {
            Ok(c) => c,
            Err(e) => {
                s.toast = Some(crate::i18n::tr_dynamic(&e.to_string()).into());
                cx.notify();
                return;
            }
        };
        if let Some(ty) = tid
            .as_deref()
            .filter(|_| own)
            .and_then(|id| s.contact_types.iter_mut().find(|t| t.id == id))
        {
            if !ty.fields.contains(&col) {
                ty.fields.push(col);
            }
        } else if let Some(c) = s.columns.iter_mut().find(|c| c.id == col) {
            // A field of every contact: a column of the list too, as before (D-159).
            c.visible = true;
        }
        self.save_columns(cx);
        self.save_contact_types(cx);
    }
}

// ---------- demo (screenshots) ----------

/// Two types and a casting's contacts (D-159), for the captures: Actor and Voice actor, four
/// actors with their fields filled, one voice actor.
pub fn demo(s: &mut Session) -> Option<ContactId> {
    use cleis_core::column::Value;
    use cleis_core::contact::Labeled;
    let tr = |x: &str| crate::i18n::tr_dynamic(x);
    let types = s.contact_types.clone();
    let actor = contact_type::new_type(
        &mut s.columns,
        &types,
        &tr("Actor"),
        "mask",
        Some("actor"),
        &tr,
    );
    let voice = contact_type::new_type(
        &mut s.columns,
        std::slice::from_ref(&actor),
        &tr("Voice actor"),
        "mic",
        Some("voice_actor"),
        &tr,
    );
    let col = |s: &Session, name: &str| {
        let n = tr(name);
        s.columns
            .iter()
            .find(|c| c.table == cleis_core::column::Table::Contacts && c.name == n)
            .map(|c| c.id.clone())
    };
    let space = s
        .spaces
        .iter()
        .find(|sp| sp.for_contacts && sp.kind == cleis_store::SpaceKind::Personal)
        .map(|sp| sp.id)?;
    let people: [(&str, &str, &str, &str, [&str; 7]); 4] = [
        (
            "Inès",
            "Marchand",
            "ines.marchand@example-agency.com",
            "+33 6 99 00 31 10",
            [
                "28–35",
                "168 cm",
                "woman",
                "Chestnut, long",
                "Green",
                "French, English, Italian",
                "Dance, riding",
            ],
        ),
        (
            "Hugo",
            "Perrin",
            "hugo.perrin@example-agency.com",
            "+33 6 99 00 31 22",
            [
                "40–50",
                "182 cm",
                "man",
                "Grey, short",
                "Brown",
                "French, Spanish",
                "Stage combat",
            ],
        ),
        (
            "Nora",
            "Lefèvre",
            "nora.lefevre@example-agency.com",
            "+33 6 99 00 31 37",
            [
                "22–28",
                "160 cm",
                "woman",
                "Black, curly",
                "Brown",
                "French, Arabic",
                "Singing",
            ],
        ),
        (
            "Sarah",
            "Roux",
            "sarah.roux@example-agency.com",
            "+33 6 99 00 31 45",
            [
                "30–38",
                "171 cm",
                "woman",
                "Blond, bob",
                "Blue",
                "French, German",
                "Piano, swimming",
            ],
        ),
    ];
    let names = [
        "Playing age",
        "Height",
        "Gender",
        "Hair",
        "Eyes",
        "Languages",
        "Skills",
    ];
    let mut first = None;
    let mut made = vec![];
    for (given, family, email, phone, vals) in people {
        let mut c = Contact::new(space);
        c.given = given.into();
        c.family = family.into();
        c.company = "Example Agency".into();
        c.emails.push(Labeled::new("Work", email.to_owned()));
        c.phones.push(Labeled::new("Mobile", phone.to_owned()));
        c.ctype = Some(actor.id.clone());
        for (n, v) in names.iter().zip(vals) {
            if let Some(id) = col(s, n) {
                let value = if *n == "Gender" {
                    Value::Choice(v.to_owned())
                } else {
                    Value::Text(v.to_owned())
                };
                c.fields.insert(id, value);
            }
        }
        if let Some(id) = col(s, "Showreel") {
            c.fields.insert(
                id,
                Value::Text(format!("vimeo.com/example-{}", given.to_lowercase())),
            );
        }
        first.get_or_insert(c.id);
        made.push(c);
    }
    let mut v = Contact::new(space);
    v.given = "Clara".into();
    v.family = "Nguyen".into();
    v.emails.push(Labeled::new(
        "Work",
        "clara.nguyen@example-voices.com".to_owned(),
    ));
    v.ctype = Some(voice.id.clone());
    if let Some(id) = col(s, "Voice") {
        v.fields.insert(id, Value::Choice("mezzo-soprano".into()));
    }
    if let Some(id) = col(s, "Languages") {
        v.fields
            .insert(id, Value::Text("French, English, Vietnamese".into()));
    }
    made.push(v);
    for c in &made {
        let _ = s.vault.put_contact(c);
    }
    s.contacts.extend(made);
    s.contact_types.push(actor.clone());
    s.contact_types.push(voice);
    let _ = s.vault.set_contact_types(&s.contact_types);
    let cols: Vec<_> = s
        .columns
        .iter()
        .filter(|c| c.table == cleis_core::column::Table::Contacts)
        .cloned()
        .collect();
    let _ = s.vault.set_contact_columns(&cols);
    s.tab = crate::app::Tab::Contacts;
    s.contacts_ui.filter = ContactFilter::Type(actor.id);
    s.selected_contact = first;
    first
}
