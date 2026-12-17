//! An item edited or made (mockups 78b "New item", 78g "Edit"): the computer's fields in one
//! column — name, username, password (the generator in a sheet: length, symbols, digits, easy
//! to read), website, where it lives; the 2FA key, the subscription and the vault's own columns
//! once they have a value or are added by "Add a field"; notes. Each value is read as on the
//! computer (`cleis_core::edit`); one that cannot be read is said and nothing is written.

use crate::app::{MobileApp, Session, Sheet, icon, round_button, sheet_line, sheet_title};
use crate::i18n::tr;
use crate::item::org_of;
use crate::theme::*;
use crate::ui;
use cleis_core::ColumnId;
use cleis_core::column::{ColumnDef, ColumnKind, ColumnScope, Table, Value};
use cleis_core::edit::{self, Field};
use cleis_core::generator::{self, GeneratorOptions};
use cleis_core::{Entry, EntryId, SpaceId};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Entity, SharedString, TestSupportExt, Window, div, px};

/// The form open over the Vault.
pub struct ItemForm {
    /// `None`: a new item.
    pub id: Option<EntryId>,
    pub space: SpaceId,
    pub name: Entity<InputState>,
    pub user: Entity<InputState>,
    pub pass: Entity<InputState>,
    pub site: Entity<InputState>,
    pub totp: Entity<InputState>,
    pub price: Entity<InputState>,
    pub renewal: Entity<InputState>,
    pub licenses: Entity<InputState>,
    pub notes: Entity<TextareaState>,
    /// The name of a field to add (Add a field › New field).
    pub new_field: Entity<InputState>,
    pub totp_on: bool,
    pub sub_on: bool,
    /// The vault's own columns shown, with their boxes.
    pub cols: Vec<(ColumnDef, Entity<InputState>)>,
    pub opts: GeneratorOptions,
    pub generated: String,
    pub error: Option<String>,
}

/// The vault's own columns that apply to a space (not the built-in ones).
pub fn custom_columns(s: &Session, space: SpaceId) -> Vec<ColumnDef> {
    let mut v: Vec<ColumnDef> = s
        .columns
        .iter()
        .filter(|c| c.table == Table::Vault && !c.builtin)
        .filter(|c| match &c.scope {
            ColumnScope::AllSpaces => true,
            ColumnScope::Space(sp) => *sp == space,
        })
        .cloned()
        .collect();
    v.sort_by_key(|c| c.order);
    v
}

/// The item's own columns that have a value, for its page.
pub fn shown_columns(s: &Session, e: &Entry) -> Vec<(ColumnDef, Value)> {
    custom_columns(s, e.space)
        .into_iter()
        .filter_map(|c| e.fields.get(&c.id).cloned().map(|v| (c, v)))
        .collect()
}

fn generate(o: &GeneratorOptions) -> String {
    generator::generate(o).unwrap_or_default()
}

impl MobileApp {
    fn edit_form(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut ItemForm)) {
        self.set(cx, |s| {
            if let Some(form) = s.edit.as_mut() {
                f(form);
            }
        });
    }

    fn input(
        &mut self,
        placeholder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        let p = crate::i18n::tr_owned(placeholder);
        let i = cx.new(|cx| InputState::new(window, cx).placeholder(p));
        let sub = cx.subscribe_in(&i, window, |_, _, _: &InputEvent, _, cx| cx.notify());
        self._subs.push(sub);
        i
    }

    /// The form opened on an item, or empty for a new one (in the place shown, else the first
    /// space of the person's own vault).
    pub fn open_edit(&mut self, id: Option<EntryId>, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.input("Name", window, cx);
        let user = self.input("Username", window, cx);
        let pass = self.input("Password", window, cx);
        let site = self.input("example.com", window, cx);
        let totp = self.input("Key or otpauth:// link", window, cx);
        let price = self.input("€15 / month", window, cx);
        let renewal = self.input("2027-01-27", window, cx);
        let licenses = self.input("1", window, cx);
        let new_field = self.input("Field name", window, cx);
        let notes = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 10)
                .placeholder(tr("Notes"))
        });
        let Some(s) = self.session() else { return };
        let entry = id
            .and_then(|id| s.entries.iter().find(|e| e.id == id))
            .cloned();
        let space = match &entry {
            Some(e) => e.space,
            None => s
                .place
                .or_else(|| {
                    s.spaces
                        .iter()
                        .find(|(sp, _)| org_of(s, *sp).is_none())
                        .map(|(sp, _)| *sp)
                })
                .unwrap_or_else(|| s.vault.home_space()),
        };
        let opts = GeneratorOptions::default();
        let mut cols = vec![];
        let mut texts: Vec<(Entity<InputState>, String)> = vec![];
        if let Some(e) = &entry {
            texts.push((name.clone(), edit::text(e, Field::Name)));
            texts.push((user.clone(), edit::text(e, Field::Username)));
            texts.push((pass.clone(), e.password.clone()));
            texts.push((site.clone(), edit::text(e, Field::Website)));
            texts.push((totp.clone(), edit::text(e, Field::Totp)));
            texts.push((price.clone(), edit::text(e, Field::Price)));
            texts.push((renewal.clone(), edit::text(e, Field::Renewal)));
            texts.push((licenses.clone(), edit::text(e, Field::Licenses)));
            for (c, v) in shown_columns(s, e) {
                let text = v.display(&c.kind);
                cols.push((c, text));
            }
        }
        let form_cols: Vec<(ColumnDef, Entity<InputState>)> = cols
            .into_iter()
            .map(|(c, text)| {
                let i = cx.new(|cx| InputState::new(window, cx));
                texts.push((i.clone(), text));
                (c, i)
            })
            .collect();
        let notes_text = entry.as_ref().map(|e| e.notes.clone()).unwrap_or_default();
        let form = ItemForm {
            id,
            space,
            name: name.clone(),
            user,
            pass,
            site,
            totp,
            price,
            renewal,
            licenses,
            notes: notes.clone(),
            new_field,
            totp_on: entry.as_ref().is_some_and(|e| e.totp.is_some()),
            sub_on: entry
                .as_ref()
                .is_some_and(|e| e.price.is_some() || e.renewal.is_some() || e.licenses.is_some()),
            cols: form_cols,
            generated: generate(&opts),
            opts,
            error: None,
        };
        if let Some(s) = self.session() {
            s.edit = Some(form);
            s.sheet = None;
        }
        for (i, text) in texts {
            i.update(cx, |i, cx| i.set_value(text, window, cx));
        }
        notes.update(cx, |i, cx| i.set_value(notes_text, window, cx));
        if id.is_none() {
            name.update(cx, |i, cx| i.focus(window, cx));
        }
        cx.notify();
    }

    pub fn close_edit(&mut self, cx: &mut Context<Self>) {
        self.set(cx, |s| {
            s.edit = None;
            s.sheet = None;
        });
    }

    /// The form written into the item (or a new one); a value that cannot be read is said and
    /// nothing is written.
    pub fn save_edit(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(f) = s.edit.as_ref() else { return };
        let read = |i: &Entity<InputState>| i.read(cx).value().to_string();
        let name = read(&f.name);
        if name.trim().is_empty() {
            return;
        }
        let currency = s.prefs.currency.clone();
        let existing =
            f.id.and_then(|id| s.entries.iter().find(|e| e.id == id))
                .cloned();
        let moved_to = existing
            .as_ref()
            .filter(|e| e.space != f.space)
            .map(|_| f.space);
        let mut e = existing.unwrap_or_else(|| Entry::new(f.space, name.trim()));
        let mut fields = vec![
            (Field::Name, read(&f.name)),
            (Field::Username, read(&f.user)),
            (Field::Password, read(&f.pass)),
            (Field::Website, read(&f.site)),
            (Field::Notes, f.notes.read(cx).value().to_string()),
        ];
        if f.totp_on {
            fields.push((Field::Totp, read(&f.totp)));
        }
        if f.sub_on {
            fields.push((Field::Price, read(&f.price)));
            fields.push((Field::Renewal, read(&f.renewal)));
            fields.push((Field::Licenses, read(&f.licenses)));
        }
        for (field, value) in fields {
            if let Err(err) = edit::apply(&mut e, field, &value, &currency) {
                let msg = err.to_string();
                if let Some(f) = s.edit.as_mut() {
                    f.error = Some(msg);
                }
                cx.notify();
                return;
            }
        }
        for (c, i) in &f.cols {
            match Value::parse(&c.kind, &read(i)) {
                Ok(Some(v)) => {
                    e.fields.insert(c.id.clone(), v);
                }
                Ok(None) => {
                    e.fields.remove(&c.id);
                }
                Err(_) => {
                    let msg = crate::trf!("“{}” cannot be read", c.name);
                    if let Some(f) = s.edit.as_mut() {
                        f.error = Some(msg);
                    }
                    cx.notify();
                    return;
                }
            }
        }
        e.touch(None);
        let id = e.id;
        let new = f.id.is_none();
        s.edit = None;
        s.sheet = None;
        if new {
            s.open = Some(id);
        }
        self.save_entry(
            e,
            Some(if new { tr("Item added") } else { tr("Saved") }),
            cx,
        );
        if let Some(to) = moved_to {
            self.move_entry(id, to, cx);
        }
    }

    /// A field added to the form (Add a field): the 2FA key, the subscription, a column of the
    /// vault, or a new text column named in the sheet.
    pub fn add_edit_field(&mut self, what: AddField, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(f) = s.edit.as_mut() else { return };
        match what {
            AddField::Totp => f.totp_on = true,
            AddField::Subscription => f.sub_on = true,
            AddField::Column(rank) => {
                let space = f.space;
                let Some(c) = custom_columns(s, space).into_iter().nth(rank) else {
                    return;
                };
                let i = cx.new(|cx| InputState::new(window, cx));
                if let Some(f) = self.session().and_then(|s| s.edit.as_mut()) {
                    f.cols.push((c, i.clone()));
                }
                i.update(cx, |i, cx| i.focus(window, cx));
            }
            AddField::New => {
                let name = f.new_field.read(cx).value().trim().to_owned();
                if name.is_empty() {
                    return;
                }
                let order = s.columns.iter().map(|c| c.order).max().unwrap_or(0) + 1;
                let c = ColumnDef {
                    id: ColumnId::custom(),
                    table: Table::Vault,
                    name,
                    kind: ColumnKind::Text,
                    scope: ColumnScope::AllSpaces,
                    builtin: false,
                    visible: false,
                    width: None,
                    order,
                };
                s.columns.push(c.clone());
                let _ = s.vault.set_vault_columns(&s.columns);
                s.dirty = true;
                let blank = f.new_field.clone();
                let i = cx.new(|cx| InputState::new(window, cx));
                if let Some(f) = self.session().and_then(|s| s.edit.as_mut()) {
                    f.cols.push((c, i.clone()));
                }
                blank.update(cx, |b, cx| b.set_value("", window, cx));
                i.update(cx, |i, cx| i.focus(window, cx));
            }
        }
        if let Some(s) = self.session() {
            s.sheet = None;
        }
        cx.notify();
    }

    /// The generated password used in the form.
    pub fn use_generated(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(f) = s.edit.as_ref() else { return };
        let (pass, value) = (f.pass.clone(), f.generated.clone());
        s.sheet = None;
        pass.update(cx, |i, cx| i.set_value(value, window, cx));
        cx.notify();
    }

    /// The generator's options changed: a new password made with them.
    pub fn regenerate(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut GeneratorOptions),
    ) {
        self.edit_form(cx, |f| {
            change(&mut f.opts);
            // A password needs some characters to be made of.
            if !(f.opts.lower || f.opts.upper || f.opts.digits || f.opts.symbols) {
                f.opts.lower = true;
            }
            f.generated = generate(&f.opts);
        });
    }
}

/// What "Add a field" adds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddField {
    Totp,
    Subscription,
    /// The rank of a column among the vault's own (`custom_columns`).
    Column(usize),
    New,
}

fn boxed(
    id: &str,
    label: &str,
    input: &Entity<InputState>,
    mono: bool,
    t: &Tokens,
) -> gpui_kit::Stateful<Div> {
    ui::field(
        id,
        label,
        div().when(mono, |d| d.font_family("Geist Mono")).child(
            Input::new(input)
                .id(SharedString::from(format!("{id}-box")))
                .appearance(false),
        ),
        t,
    )
}

/// The form (78b, 78g): Cancel, the item's name or "New item", Save (or Done when editing).
pub fn edit_screen(s: &Session, f: &ItemForm, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let editing = f.id.is_some();
    let can = !f.name.read(cx).value().trim().is_empty();
    let title = if editing {
        f.id.and_then(|id| s.entries.iter().find(|e| e.id == id))
            .map_or("Edit".to_owned(), |e| e.name.clone())
    } else {
        "New item".to_owned()
    };
    let bar = div()
        .h(px(48.))
        .px(px(14.))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .id("m-edit-cancel")
                .w(px(70.))
                .cursor_pointer()
                .child(tr("Cancel"))
                .on_click(cx.listener(|this, _, _, cx| this.close_edit(cx)))
                .test_support(),
        )
        .child(
            div()
                .id("m-edit-title")
                .flex_1()
                .min_w_0()
                .truncate()
                .text_center()
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .child(title)
                .test_support(),
        )
        .child(
            div()
                .id("m-edit-save")
                .w(px(70.))
                .flex()
                .justify_end()
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(if can { t.accent_text } else { t.faint })
                .when(can, |d| d.cursor_pointer())
                .child(if editing { tr("Done") } else { tr("Save") })
                .on_click(cx.listener(|this, _, _, cx| this.save_edit(cx)))
                .test_support(),
        );
    let main = ui::group(t)
        .child(boxed("m-edit-name", "Name", &f.name, false, t))
        .child(boxed("m-edit-user", "Username", &f.user, false, t))
        .child(
            div()
                .relative()
                .child(boxed("m-edit-pass", "Password", &f.pass, true, t))
                .child(
                    div().absolute().right(px(6.)).top(px(9.)).child(
                        round_button("m-edit-generate".into(), "refresh", t)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.regenerate(cx, |_| {});
                                this.set(cx, |s| s.sheet = Some(Sheet::Generator));
                            }))
                            .test_support(),
                    ),
                ),
        )
        .child(boxed("m-edit-site", "Website", &f.site, false, t).border_b_0());
    let place = ui::group(t)
        .child(
            ui::field(
                "m-edit-where",
                tr("Where"),
                ui::chosen(crate::item::where_of(s, f.space), t),
                t,
            )
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| this.set(cx, |s| s.sheet = Some(Sheet::Where))))
            .test_support(),
        )
        .when(f.totp_on, |d| {
            d.child(
                boxed("m-edit-totp", "2FA key", &f.totp, true, t).child(
                    div()
                        .id("m-edit-totp-scan")
                        .ml(px(8.))
                        .p(px(6.))
                        .cursor_pointer()
                        .child(crate::app::icon("qr", 18., t.muted))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set(cx, |s| s.sheet = Some(Sheet::ScanTotp))
                        }))
                        .test_support(),
                ),
            )
        });
    let mut cols = ui::group(t);
    for (c, i) in &f.cols {
        cols = cols.child(boxed(
            &format!("m-edit-col-{}", c.id.0),
            &c.name,
            i,
            false,
            t,
        ));
    }
    div().flex_1().min_h_0().flex().flex_col().child(bar).child(
        div()
            .id("m-edit-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .pb(px(24.))
            .when_some(f.error.clone(), |d, e| {
                d.child(
                    div()
                        .id("m-edit-error")
                        .mx(px(14.))
                        .mt(px(6.))
                        .px(px(12.))
                        .py(px(8.))
                        .rounded(RADIUS)
                        .bg(t.danger_bg)
                        .text_size(TEXT_SM)
                        .text_color(t.danger)
                        .child(e)
                        .test_support(),
                )
            })
            .child(main)
            .child(place)
            .when(f.sub_on, |d| {
                d.child(ui::section(tr("Subscription"), t)).child(
                    ui::group(t)
                        .child(boxed("m-edit-price", "Price", &f.price, false, t))
                        .child(boxed("m-edit-renewal", "Renewal", &f.renewal, false, t))
                        .child(boxed("m-edit-licenses", "Licenses", &f.licenses, false, t)),
                )
            })
            .when(!f.cols.is_empty(), |d| {
                d.child(ui::section(tr("Columns"), t)).child(cols)
            })
            .child(
                ui::group(t).child(
                    div()
                        .id("m-edit-notes")
                        .px(px(14.))
                        .py(px(8.))
                        .child(Textarea::new(&f.notes).appearance(false)),
                ),
            )
            .child(
                ui::group(t).child(
                    div()
                        .id("m-edit-add-field")
                        .h(px(48.))
                        .px(px(14.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_color(t.accent_text)
                        .cursor_pointer()
                        .child(icon("plus", 15., t.accent_text))
                        .child(tr("Add a field"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set(cx, |s| s.sheet = Some(Sheet::AddField))
                        }))
                        .test_support(),
                ),
            ),
    )
}

fn toggle_chip(id: &str, label: &str, on: bool, t: &Tokens) -> gpui_kit::Stateful<Div> {
    div()
        .id(SharedString::from(id.to_owned()))
        .h(px(32.))
        .px(px(12.))
        .rounded(px(16.))
        .border_1()
        .border_color(if on { t.accent } else { t.line_strong })
        .flex()
        .items_center()
        .text_size(TEXT_SM)
        .text_color(t.text)
        .cursor_pointer()
        .child(label.to_owned())
}

/// The generator (78b): the password, its length, what it is made of; Use.
pub fn generator_sheet(f: &ItemForm, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let o = f.opts;
    let frac = (o.length as f32 - 8.) / (64. - 8.);
    div()
        .flex()
        .flex_col()
        .child(sheet_title(tr("Password"), t))
        .child(
            div()
                .mx(px(16.))
                .px(px(12.))
                .h(px(48.))
                .rounded(RADIUS)
                .bg(t.bg)
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .id("m-gen-value")
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family("Geist Mono")
                        .text_size(TEXT_LG)
                        .child(f.generated.clone())
                        .test_support(),
                )
                .child(
                    round_button("m-gen-again".into(), "refresh", t)
                        .on_click(cx.listener(|this, _, _, cx| this.regenerate(cx, |_| {})))
                        .test_support(),
                ),
        )
        .child(
            div()
                .mx(px(16.))
                .mt(px(14.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(div().flex_1().child(tr("Length")))
                .child(
                    round_button("m-gen-shorter".into(), "minus", t)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.regenerate(cx, |o| o.length = o.length.saturating_sub(1).max(8))
                        }))
                        .test_support(),
                )
                .child(
                    div()
                        .id("m-gen-length")
                        .w(px(28.))
                        .text_center()
                        .child(o.length.to_string())
                        .test_support(),
                )
                .child(
                    round_button("m-gen-longer".into(), "plus", t)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.regenerate(cx, |o| o.length = (o.length + 1).min(64))
                        }))
                        .test_support(),
                ),
        )
        .child(
            div()
                .mx(px(16.))
                .mt(px(6.))
                .h(px(3.))
                .rounded(px(2.))
                .bg(t.line_strong)
                .child(
                    div()
                        .h_full()
                        .w(gpui_kit::relative(frac))
                        .rounded(px(2.))
                        .bg(t.accent),
                ),
        )
        .child(
            div()
                .mx(px(16.))
                .mt(px(14.))
                .mb(px(16.))
                .flex()
                .gap(px(8.))
                .child(
                    toggle_chip("m-gen-symbols", "Symbols", o.symbols, t)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.regenerate(cx, |o| o.symbols = !o.symbols)
                        }))
                        .test_support(),
                )
                .child(
                    toggle_chip("m-gen-digits", "Digits", o.digits, t)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.regenerate(cx, |o| o.digits = !o.digits)
                        }))
                        .test_support(),
                )
                .child(
                    toggle_chip("m-gen-easy", "Easy to read", o.avoid_ambiguous, t)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.regenerate(cx, |o| o.avoid_ambiguous = !o.avoid_ambiguous)
                        }))
                        .test_support(),
                ),
        )
        .child(
            ui::wide("m-gen-use", tr("Use"), true, t)
                .on_click(cx.listener(|this, _, window, cx| this.use_generated(window, cx)))
                .test_support(),
        )
}

/// Where the item goes: the spaces of its organization (an organization's item stays in it),
/// or every space for a new or personal one.
pub fn where_sheet(s: &Session, f: &ItemForm, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let fixed =
        f.id.and_then(|id| s.entries.iter().find(|e| e.id == id))
            .and_then(|e| org_of(s, e.space).map(str::to_owned));
    let mut d = div()
        .id("m-where-list")
        .flex()
        .flex_col()
        .child(sheet_title(tr("Where"), t));
    let groups = crate::item::space_groups(s, fixed.as_deref());
    for (org, spaces) in groups {
        d = d.child(
            div()
                .px(px(22.))
                .pt(px(8.))
                .pb(px(4.))
                .text_size(TEXT_SM)
                .text_color(t.faint)
                .child(org.unwrap_or_else(|| tr("My vault").into()).to_uppercase()),
        );
        for (sp, name) in spaces {
            d = d.child(
                sheet_line(format!("m-where-{sp}"), name, sp == f.space, t)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.edit_form(cx, |f| f.space = sp);
                        this.set(cx, |s| s.sheet = None);
                    }))
                    .test_support(),
            );
        }
    }
    div().child(d)
}

/// "Add a field": the 2FA key, the subscription, the vault's columns not shown yet, a new one.
pub fn add_field_sheet(s: &Session, f: &ItemForm, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let mut d = div()
        .flex()
        .flex_col()
        .child(sheet_title(tr("Add a field"), t));
    if !f.totp_on {
        d = d.child(
            sheet_line("m-add-totp".into(), tr("2FA key").into(), false, t)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.add_edit_field(AddField::Totp, window, cx)
                }))
                .test_support(),
        );
    }
    if !f.sub_on {
        d = d.child(
            sheet_line(
                "m-add-subscription".into(),
                tr("Subscription").into(),
                false,
                t,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.add_edit_field(AddField::Subscription, window, cx)
            }))
            .test_support(),
        );
    }
    for (rank, c) in custom_columns(s, f.space).into_iter().enumerate() {
        if f.cols.iter().any(|(x, _)| x.id == c.id) {
            continue;
        }
        d = d.child(
            sheet_line(format!("m-add-col-{}", c.id.0), c.name.clone(), false, t)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.add_edit_field(AddField::Column(rank), window, cx)
                }))
                .test_support(),
        );
    }
    d.child(
        div()
            .mx(px(16.))
            .mt(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .child(Input::new(&f.new_field).id("m-add-new-name")),
            )
            .child(
                div()
                    .id("m-add-new")
                    .h(px(36.))
                    .px(px(14.))
                    .rounded(px(18.))
                    .bg(t.accent)
                    .flex()
                    .items_center()
                    .text_color(gpui_kit::white())
                    .cursor_pointer()
                    .child(tr("Add"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.add_edit_field(AddField::New, window, cx)
                    }))
                    .test_support(),
            ),
    )
}

/// The 2FA key read by the camera (78b, D-295): the camera's frame, the QR that a site shows
/// when 2FA is turned on.
pub fn scan_sheet(
    scan: Option<&crate::scan::Scan>,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .child(sheet_title(tr("Scan the 2FA code"), t))
        .child(crate::pairing::camera_box(scan, t, cx))
        .child(div().h(px(12.)))
        .child(div().id("m-scan-totp").test_support())
}
