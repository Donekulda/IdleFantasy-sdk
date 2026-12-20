//! Content naming rules (`docs/design/content-naming.md`): table keys are `snake_case`.

mod common;

use common::{Mem, with_mod};
use serde_json::json;

fn key_errors(path: &str, entries: serde_json::Value) -> Vec<String> {
    let layer = Mem::new().put(path, entries);
    let report = with_mod(&layer).unwrap().validate();
    report
        .errors
        .iter()
        .filter(|i| i.message.contains("snake_case"))
        .map(|i| format!("{}:{}:{}", i.layer, i.file, i.key))
        .collect()
}

#[test]
fn a_key_that_is_not_snake_case_is_an_error() {
    for bad in [
        "Iron_Ore",
        "iron-ore",
        "iron ore",
        "iron__ore",
        "_ore",
        "ore_",
        "",
    ] {
        let errors = key_errors(
            "variables",
            json!({ "int": { bad: { "value": 1, "doc": "d" } } }),
        );
        assert_eq!(errors.len(), 1, "key `{bad}` gave {errors:?}");
    }
}

#[test]
fn an_error_names_layer_file_and_key() {
    let errors = key_errors(
        "variables",
        json!({ "int": { "BadName": { "value": 1, "doc": "d" } } }),
    );
    assert_eq!(
        errors,
        ["my_mod:data/android_base/defines/my_mod_variables.json:BadName"]
    );
}

#[test]
fn digits_and_single_underscores_are_allowed() {
    let errors = key_errors(
        "variables",
        json!({ "int": { "tier_2_bonus": { "value": 1, "doc": "d" } } }),
    );
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn a_key_removed_by_a_later_mod_is_not_checked() {
    let adds = Mem::new().put(
        "variables",
        json!({ "int": { "BadName": { "value": 1, "doc": "d" } } }),
    );
    let removes = Mem::new().put("variables", json!({ "int": { "BadName": null } }));
    let report = common::with_mods(&[&adds, &removes]).unwrap().validate();
    let errors: Vec<_> = report
        .errors
        .iter()
        .filter(|i| i.message.contains("snake_case"))
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
}
