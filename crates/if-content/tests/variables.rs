//! `variables.json` and `curves.json`: values, references between variables, and their validation.

mod common;

use common::{Mem, with_mod};
use if_content::{Content, CurveForm, Num};
use serde_json::{Value, json};

fn var(value: &Value) -> Value {
    json!({ "value": value, "doc": "test" })
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "test helper: callers build the JSON inline"
)]
fn load(entries: Value) -> Content {
    with_mod(&Mem::new().put("variables", json!({ "float": entries }))).unwrap()
}

fn blocks(file: Value) -> Result<Content, if_content::ContentError> {
    with_mod(&Mem::new().put("variables", file))
}

fn errors(c: &Content, key: &str) -> Vec<String> {
    c.validate()
        .errors
        .iter()
        .filter(|i| i.key.starts_with(key))
        .map(|i| format!("{}: {}", i.key, i.message))
        .collect()
}

#[test]
fn shipped_variables_hold_the_chance_defaults() {
    let c = common::android_base();
    assert_eq!(c.variable("chance_scale"), Some(10_000.0));
    assert_eq!(c.variable("entropy"), Some(0.0));
    assert_eq!(c.variable("chaos_intervention_max"), Some(0.5));
    assert_eq!(c.variable("chaos_intervention_max_extra"), Some(1.0));
    assert_eq!(c.variable("nope"), None);
}

#[test]
fn shipped_chaos_curve_is_quadratic_in_a_variable() {
    let c = common::android_base();
    let curve = &c.curves.get("chaos_intervention").unwrap().curve;
    let CurveForm::Quadratic { coefficient } = curve;
    assert_eq!(
        coefficient,
        &Num::Var {
            var: "chaos_intervention_max".into()
        }
    );
}

#[test]
fn a_chain_of_variables_resolves_to_the_last_number() {
    let c = load(json!({
        "a": var(&json!({ "var": "b" })),
        "b": var(&json!({ "var": "c" })),
        "c": var(&json!(7)),
    }));
    assert_eq!(c.variable("a"), Some(7.0));
    assert!(errors(&c, "a").is_empty());
}

#[test]
fn a_mod_override_changes_what_refers_to_it() {
    let c = load(json!({ "chaos_intervention_max": var(&json!(0.25)) }));
    assert_eq!(c.variable("chaos_intervention_max"), Some(0.25));
}

#[test]
fn a_cycle_is_an_error_and_has_no_value() {
    let c = load(json!({
        "a": var(&json!({ "var": "b" })),
        "b": var(&json!({ "var": "a" })),
    }));
    assert_eq!(c.variable("a"), None);
    assert!(
        errors(&c, "a")[0].contains("cycle"),
        "{:?}",
        errors(&c, "a")
    );
    assert!(errors(&c, "b")[0].contains("cycle"));
}

#[test]
fn a_reference_to_a_missing_variable_is_an_error() {
    let c = load(json!({ "a": var(&json!({ "var": "missing" })) }));
    assert_eq!(c.variable("a"), None);
    assert!(errors(&c, "a")[0].contains("missing"));
}

#[test]
fn a_variable_needs_a_doc() {
    let c = load(json!({ "a": { "value": 1, "doc": " " } }));
    assert!(errors(&c, "a")[0].contains("doc"));
}

#[test]
fn a_curve_needs_a_doc_and_a_known_variable() {
    let layer = Mem::new().put(
        "curves",
        json!({ "c": { "doc": "", "curve": { "quadratic": { "coefficient": { "var": "missing" } } } } }),
    );
    let c = with_mod(&layer).unwrap();
    let found = errors(&c, "c").join(" | ");
    assert!(
        found.contains("doc") && found.contains("missing"),
        "{found}"
    );
}

#[test]
fn a_clock_variable_out_of_range_is_an_error() {
    let c = load(json!({
        "cycle_seconds": var(&json!(0)),
        "ticks_per_game_second": var(&json!(2.5)),
        "offline_efficiency": var(&json!(-1)),
    }));
    for name in [
        "cycle_seconds",
        "ticks_per_game_second",
        "offline_efficiency",
    ] {
        assert!(!errors(&c, name).is_empty(), "{name}");
    }
}

#[test]
fn pouch_slots_accepts_up_to_128() {
    for (n, ok) in [(0, false), (1, true), (128, true), (129, false)] {
        let c = blocks(json!({ "int": { "pouch_slots": var(&json!(n)) } })).unwrap();
        assert_eq!(errors(&c, "pouch_slots").is_empty(), ok, "{n}");
    }
}

#[test]
fn each_block_gives_its_type() {
    let c = common::android_base();
    assert_eq!(c.variable("pouch_slots"), Some(1.0));
    assert_eq!(c.flag("anticheat_enabled"), Some(true));
    assert_eq!(c.text("clock_daily_quests"), Some("real"));
    assert_eq!(c.variable("anticheat_enabled"), None);
    assert_eq!(c.flag("pouch_slots"), None);
}

#[test]
fn a_mod_may_remove_a_variable_through_any_block() {
    let c = blocks(json!({ "int": { "pouch_slots": null } })).unwrap();
    assert_eq!(c.variable("pouch_slots"), None);
}

#[test]
fn a_value_of_another_type_than_its_block_is_an_error() {
    let c = blocks(json!({
        "int": { "a": var(&json!(1.5)), "b": var(&json!("x")), "c": var(&json!({ "var": "a" })) },
        "bool": { "anticheat_enabled": var(&json!(1)) },
    }))
    .unwrap();
    for name in ["a", "b", "c", "anticheat_enabled"] {
        assert!(!errors(&c, name).is_empty(), "{name}");
    }
}

#[test]
fn an_unknown_block_or_a_name_in_two_blocks_does_not_load() {
    assert!(blocks(json!({ "entropy": var(&json!(0)) })).is_err());
    assert!(
        blocks(json!({ "int": { "a": var(&json!(1)) }, "float": { "a": var(&json!(1)) } }))
            .is_err()
    );
}

#[test]
fn an_unknown_clock_kind_is_an_error() {
    let c = blocks(json!({ "string": { "clock_daily_quests": var(&json!("lunar")) } })).unwrap();
    assert!(!errors(&c, "clock_daily_quests").is_empty());
}
