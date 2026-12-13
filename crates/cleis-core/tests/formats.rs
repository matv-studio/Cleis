//! D-251: the formats Reelin reads and writes in the same organization stay as they are. Each
//! fixture (written from the demo by `write_format_fixtures` in cleis-app) is read into its type
//! and written again: a field renamed, removed or added without a default fails here, and the
//! change must be announced to Reelin (docs/FORMATS.md).

use serde::Serialize;
use serde::de::DeserializeOwned;

fn same<T: Serialize + DeserializeOwned>(name: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/formats")
        .join(format!("{name}.json"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
    let fixture: serde_json::Value = serde_json::from_str(&text).unwrap();
    let value: T = serde_json::from_value(fixture.clone())
        .unwrap_or_else(|e| panic!("{name}: no longer read: {e}"));
    let again = serde_json::to_value(&value).unwrap();
    assert_eq!(again, fixture, "{name}: written differently");
}

#[test]
fn shared_formats_stay() {
    use cleis_core::billing::*;
    same::<cleis_core::Contact>("contact");
    same::<cleis_core::contact_type::SharedType>("ctype");
    same::<cleis_core::contact::SharedLabels>("clabel");
    same::<Settings>("bset");
    same::<Rates>("brates");
    same::<Costs>("bcosts");
    same::<Quote>("bquote");
    same::<Invoice>("binvoice");
    same::<Purchase>("bpurchase");
    same::<ProjectBill>("bproj");
    same::<Shared>("bshared");
}
