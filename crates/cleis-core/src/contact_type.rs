//! Contact types (D-159): a name, an icon and the fields its contacts show (custom columns of
//! the contacts, shared between types: "Languages" is the same field for an actor and a voice
//! actor). A contact without a type is "Default": it shows the custom columns of no type.

use crate::column::{ChoiceOption, ColumnDef, ColumnKind, Table};
use crate::ids::ColumnId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactType {
    pub id: String,
    pub name: String,
    /// An icon of the app (`mask`, `mic`, `building`…).
    pub icon: String,
    /// Its fields, in the order shown.
    pub fields: Vec<ColumnId>,
    /// The model it was made from (`actor`, `voice_actor`…): what "Add a field" suggests.
    #[serde(default)]
    pub preset: Option<String>,
    /// Where it was made (30/11/2026): `None` for My contacts, else the organization's key; it
    /// is listed and offered there only.
    #[serde(default)]
    pub owner: Option<String>,
    /// Its icon shown in the sidebar (01/12/2026): chosen by the user; otherwise a folder's.
    #[serde(default)]
    pub show_icon: bool,
}

/// An organization's type as its members receive it (D-161): the type and the definitions of
/// its fields (contacts columns), so a member sees the same fields with the same ids.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SharedType {
    pub ty: ContactType,
    pub fields: Vec<ColumnDef>,
    pub updated: i64,
}

/// The icons a type can take: a folder's, and some of people's trades.
pub const TYPE_ICONS: [&str; 6] = ["mask", "mic", "ruler", "camera", "palette", "building"];

/// A field offered for a type: its name and kind.
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub name: &'static str,
    pub kind: ColumnKind,
}

/// A model of type: its key, name, icon, the fields it starts with and those offered later.
pub struct Preset {
    pub key: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    pub fields: &'static [&'static str],
    pub more: &'static [&'static str],
}

pub const PRESETS: [Preset; 4] = [
    Preset {
        key: "actor",
        name: "Actor",
        icon: "mask",
        fields: &[
            "Playing age",
            "Height",
            "Gender",
            "Hair",
            "Eyes",
            "Languages",
            "Skills",
            "Showreel",
        ],
        more: &["Accents", "Clothing size", "Available from", "Agent"],
    },
    Preset {
        key: "voice_actor",
        name: "Voice actor",
        icon: "mic",
        fields: &["Voice", "Vocal range", "Languages", "Demo reel"],
        more: &["Accents", "Home studio", "Available from", "Agent"],
    },
    Preset {
        key: "crew",
        name: "Crew",
        icon: "camera",
        fields: &["Department", "Day rate", "Kit"],
        more: &["Union", "Available from", "Driving licence"],
    },
    Preset {
        key: "company",
        name: "Company",
        icon: "building",
        fields: &["VAT number", "Registration number", "Industry"],
        more: &["Payment terms", "Opening hours"],
    },
];

fn choice(labels: &[&str]) -> ColumnKind {
    ColumnKind::Choice {
        options: labels
            .iter()
            .map(|l| ChoiceOption {
                id: crate::text::fold(l).replace(' ', "-"),
                label: (*l).to_owned(),
                tone: None,
            })
            .collect(),
    }
}

/// The kind of a field of the models, by its name.
pub fn kind_of(name: &str) -> ColumnKind {
    match name {
        "Height" | "Playing age" => ColumnKind::Text,
        "Day rate" => ColumnKind::Number { decimals: 0 },
        "Gender" => choice(&["Woman", "Man", "Non-binary"]),
        "Voice" => choice(&[
            "Bass",
            "Baritone",
            "Tenor",
            "Alto",
            "Mezzo-soprano",
            "Soprano",
        ]),
        "Showreel" | "Demo reel" => ColumnKind::Url,
        "Available from" => ColumnKind::Date,
        "Home studio" | "Driving licence" => ColumnKind::Checkbox,
        _ => ColumnKind::Text,
    }
}

/// `kind` with its choices named in the reader's language (their ids stay).
pub fn translated(kind: ColumnKind, tr: &dyn Fn(&str) -> String) -> ColumnKind {
    match kind {
        ColumnKind::Choice { options } => ColumnKind::Choice {
            options: options
                .into_iter()
                .map(|o| ChoiceOption {
                    label: tr(&o.label),
                    ..o
                })
                .collect(),
        },
        k => k,
    }
}

pub fn preset(key: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.key == key)
}

/// What "Add a field" suggests for `t`: the fields of its model it does not show yet.
pub fn suggestions(
    t: &ContactType,
    cols: &[ColumnDef],
    tr: &dyn Fn(&str) -> String,
) -> Vec<Suggestion> {
    let Some(p) = t.preset.as_deref().and_then(preset) else {
        return vec![];
    };
    let shown = |name: &str| {
        let f = crate::text::fold(&tr(name));
        t.fields.iter().any(|id| {
            cols.iter()
                .any(|c| &c.id == id && crate::text::fold(&c.name) == f)
        })
    };
    p.fields
        .iter()
        .chain(p.more)
        .filter(|n| !shown(n))
        .map(|n| Suggestion {
            name: n,
            kind: kind_of(n),
        })
        .collect()
}

/// The column of the contacts named `name` (any case), or a new one of `kind`: a field is
/// shared by every type that shows it.
///
/// Returns the column and whether it is one of a type (or new): a field of every contact
/// (a column of the list made before the types) stays so and is not taken by a type.
pub fn field_named(
    cols: &mut Vec<ColumnDef>,
    types: &[ContactType],
    name: &str,
    kind: ColumnKind,
) -> Result<(ColumnId, bool), crate::column::ColumnError> {
    let f = crate::text::fold(name.trim());
    if let Some(c) = cols
        .iter()
        .find(|c| c.table == Table::Contacts && crate::text::fold(&c.name) == f)
    {
        let own = !c.builtin && typed(types, &c.id);
        return Ok((c.id.clone(), own));
    }
    let id = crate::column::add_custom(
        cols,
        Table::Contacts,
        name,
        kind,
        crate::column::ColumnScope::AllSpaces,
    )?;
    // Shown in the inspector; in the list only when the type is chosen (or asked in Columns).
    if let Some(c) = cols.iter_mut().find(|c| c.id == id) {
        c.visible = false;
    }
    Ok((id, true))
}

/// A new type from a model (its fields made or reused), or blank (`preset` = None).
pub fn new_type(
    cols: &mut Vec<ColumnDef>,
    types: &[ContactType],
    name: &str,
    icon: &str,
    preset: Option<&str>,
    tr: &dyn Fn(&str) -> String,
) -> ContactType {
    let mut fields = vec![];
    if let Some(p) = preset.and_then(self::preset) {
        for f in p.fields {
            if let Ok((id, true)) = field_named(cols, types, &tr(f), translated(kind_of(f), tr)) {
                fields.push(id);
            }
        }
    }
    ContactType {
        id: crate::ids::ColumnId::custom().0,
        name: name.trim().to_owned(),
        icon: icon.to_owned(),
        fields,
        preset: preset.map(str::to_owned),
        owner: None,
        show_icon: false,
    }
}

/// Whether a custom column belongs to a type (else it is shown for every contact).
pub fn typed(types: &[ContactType], id: &ColumnId) -> bool {
    types.iter().any(|t| t.fields.contains(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_are_shared_and_suggested() {
        let mut cols = crate::column::default_contact_columns();
        let tr = |x: &str| x.to_owned();
        // A field of every contact made before the types: not taken by the Company type.
        crate::column::add_custom(
            &mut cols,
            Table::Contacts,
            "VAT number",
            ColumnKind::Text,
            crate::column::ColumnScope::AllSpaces,
        )
        .unwrap();
        let actor = new_type(&mut cols, &[], "Actor", "mask", Some("actor"), &tr);
        let voice = new_type(
            &mut cols,
            std::slice::from_ref(&actor),
            "Voice actor",
            "mic",
            Some("voice_actor"),
            &tr,
        );
        let company = new_type(&mut cols, &[], "Company", "building", Some("company"), &tr);
        assert_eq!(
            company.fields.len(),
            2,
            "VAT number stays a field of every contact"
        );
        assert_eq!(actor.fields.len(), 8);
        let lang = |t: &ContactType| {
            t.fields
                .iter()
                .find(|id| cols.iter().any(|c| &c.id == *id && c.name == "Languages"))
                .cloned()
        };
        assert!(lang(&actor).is_some());
        assert_eq!(lang(&actor), lang(&voice), "one Languages field for both");
        let s = suggestions(&actor, &cols, &tr);
        assert!(s.iter().any(|x| x.name == "Accents"));
        assert!(!s.iter().any(|x| x.name == "Height"), "already shown");
        assert!(typed(std::slice::from_ref(&actor), &actor.fields[0]));
        let c = cols.iter().find(|c| c.id == actor.fields[0]).unwrap();
        assert!(!c.visible, "not a column of the list by default");
        assert!(matches!(kind_of("Gender"), ColumnKind::Choice { .. }));
    }
}
