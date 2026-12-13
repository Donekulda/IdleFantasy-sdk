//! Open equipment `tags` (ADR 0003): parsing, defaults and the tag rules.

mod common;

use if_content::{Content, EquipmentData};
use serde_json::json;

#[expect(
    clippy::needless_pass_by_value,
    reason = "test helper: callers build the JSON inline"
)]
fn item(extra: serde_json::Value) -> EquipmentData {
    let mut v = json!({ "name": "x", "display_name": "X", "slot": "head" });
    v.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    serde_json::from_value(v).unwrap()
}

#[test]
fn tags_default_to_empty_and_are_not_written_back_when_empty() {
    let e = item(json!({}));
    assert!(e.tags.is_empty());
    assert!(serde_json::to_value(&e).unwrap().get("tags").is_none());
}

#[test]
fn tags_are_open_strings() {
    let e = item(json!({ "tags": ["dragon", "Forager", "my mod: fancy"] }));
    assert_eq!(e.tags, ["dragon", "Forager", "my mod: fancy"]);
    assert!(e.has_tag("dragon"));
    assert!(!e.has_tag("dragons"));
    assert_eq!(serde_json::to_value(&e).unwrap()["tags"], json!(e.tags));
}

#[test]
fn the_shipped_content_declares_no_tags_yet() {
    let c = common::android_base();
    assert!(c.equipment.values().all(|e| e.tags.is_empty()));
}

fn report_for(tags: serde_json::Value) -> (Vec<String>, Vec<String>) {
    let mut c = common::android_base();
    let e = c.equipment.values_mut().next().unwrap();
    e.tags = serde_json::from_value(tags).unwrap();
    let r = c.validate();
    let messages = |v: Vec<if_content::ValidationIssue>| v.into_iter().map(|i| i.message).collect();
    (messages(r.errors), messages(r.warnings))
}

#[test]
fn good_tags_validate_clean() {
    let (errors, warnings) = report_for(json!(["dragon", "forager"]));
    assert!(
        errors.is_empty() && warnings.is_empty(),
        "{errors:?} {warnings:?}"
    );
}

#[test]
fn empty_or_padded_tags_are_errors() {
    for bad in [json!([""]), json!([" dragon"]), json!(["dragon "])] {
        let (errors, _) = report_for(bad.clone());
        assert!(
            errors
                .iter()
                .any(|m| m.contains("non-empty without surrounding whitespace")),
            "{bad}: {errors:?}"
        );
    }
}

#[test]
fn a_repeated_tag_is_a_warning_not_an_error() {
    let (errors, warnings) = report_for(json!(["dragon", "dragon"]));
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(warnings, ["tag `dragon` is listed twice"]);
}
