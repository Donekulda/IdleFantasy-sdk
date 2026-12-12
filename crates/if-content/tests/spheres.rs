//! `spheres.json` and `effects.json` validation.

mod common;

use common::{Mem, with_mod};
use serde_json::{Value, json};

fn errors(path: &str, entries: Value) -> Vec<String> {
    with_mod(&Mem::default().with(path, entries))
        .unwrap()
        .validate()
        .errors
        .iter()
        .map(|i| format!("{}: {}", i.key, i.message))
        .collect()
}

fn sphere(extra: &Value) -> Value {
    let mut base = json!({ "doc": "d", "kind": "event", "activation": "always" });
    base.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    base
}

#[test]
fn a_sphere_cannot_inherit_itself_or_a_missing_one() {
    let found = errors(
        "spheres.json",
        json!({
            "a": sphere(&json!({ "extends": ["b"] })),
            "b": sphere(&json!({ "extends": ["a"] })),
            "c": sphere(&json!({ "extends": ["nowhere"] })),
        }),
    )
    .join(" | ");
    assert!(
        found.contains("a.extends") && found.contains("b.extends"),
        "{found}"
    );
    assert!(found.contains("unknown sphere `nowhere`"), "{found}");
}

#[test]
fn a_source_takes_a_star_or_ids() {
    let found = errors(
        "spheres.json",
        json!({ "a": sphere(&json!({ "rules": [ { "effect": "deny", "action": "apply_modifier",
            "selector": { "sources": { "gear": "all" } } } ] })) }),
    );
    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn an_effect_needs_a_positive_duration_and_a_stack_limit_only_when_it_stacks() {
    let effect = |lasts: Value, refresh: &str, stack_max: u32| json!({ "doc": "d", "lasts": lasts, "refresh": refresh, "stack_max": stack_max });
    let found = errors(
        "effects.json",
        json!({
            "zero": effect(json!({ "hours": 0 }), "extend", 0),
            "no_max": effect(json!("session"), "stack", 0),
            "stray_max": effect(json!("session"), "extend", 3),
            "fine": effect(json!({ "charges": 1 }), "stack", 3),
        }),
    );
    assert_eq!(found.len(), 3, "{found:?}");
}
