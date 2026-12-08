//! Equipment sets (`equipment_sets.json`): parsing, layering and validator rule V23.

use std::borrow::Cow;
use std::collections::BTreeMap;

use if_content::{
    Content, ContentSource, EmbeddedContent, EquipmentSetData, Layer, SetStacking, SourceError,
    Table,
};
use serde_json::{Value, json};

fn base() -> Content {
    Content::embedded().unwrap()
}

fn set(v: Value) -> EquipmentSetData {
    serde_json::from_value(v).unwrap_or_else(|e| panic!("{e}"))
}

fn xp(value: f64) -> Value {
    json!({ "kind": "xp", "skill": "mining", "value": value })
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "test helper: callers build the JSON inline"
)]
fn named(items: Value, thresholds: Value) -> Value {
    json!({ "name": "set_test", "selector": { "items": items }, "thresholds": thresholds })
}

/// Validates the base content with one extra set and returns (errors, warnings) as messages.
fn check(value: Value) -> (Vec<String>, Vec<String>) {
    check_in(base(), value)
}

fn check_in(mut c: Content, value: Value) -> (Vec<String>, Vec<String>) {
    c.equipment_sets.insert("test_set".to_owned(), set(value));
    let r = c.validate();
    let text = |v: Vec<if_content::ValidationIssue>| v.into_iter().map(|i| i.message).collect();
    (text(r.errors), text(r.warnings))
}

fn has(messages: &[String], needle: &str) -> bool {
    messages.iter().any(|m| m.contains(needle))
}

#[test]
fn the_shipped_content_has_no_sets_yet_but_the_file_is_embedded() {
    assert!(base().equipment_sets.is_empty());
    assert!(EmbeddedContent.read("equipment_sets.json").is_ok());
}

#[test]
fn a_set_parses_with_defaults() {
    let s = set(named(
        json!(["bronze_med_helmet"]),
        json!([{ "pieces": 1, "modifiers": [xp(5.0)] }]),
    ));
    assert_eq!(s.stacking, SetStacking::Cumulative);
    assert!(s.requires.is_always());
    assert_eq!(s.selector.items, ["bronze_med_helmet"]);
    assert!(s.selector.tags.is_empty());
    let back = serde_json::to_value(&s).unwrap();
    assert!(back.get("requires").is_none());
    assert!(back["selector"].get("tags").is_none());
    assert_eq!(back["stacking"], "cumulative");
}

#[test]
fn stacking_is_a_closed_enum() {
    let mut v = named(
        json!(["bronze_med_helmet"]),
        json!([{ "pieces": 1, "modifiers": [xp(1.0)] }]),
    );
    v["stacking"] = json!("highest");
    assert_eq!(set(v.clone()).stacking, SetStacking::Highest);
    v["stacking"] = json!("average");
    assert!(serde_json::from_value::<EquipmentSetData>(v).is_err());
}

#[derive(Default)]
struct Mem(BTreeMap<String, String>);

impl ContentSource for Mem {
    fn read(&self, path: &str) -> Result<Cow<'static, str>, SourceError> {
        self.0
            .get(path)
            .map(|t| Cow::Owned(t.clone()))
            .ok_or(SourceError::Missing)
    }

    fn files(&self) -> Result<Vec<String>, SourceError> {
        Ok(self.0.keys().cloned().collect())
    }
}

#[test]
fn a_mod_can_add_a_set_through_its_layer() {
    let mut mem = Mem::default();
    mem.0.insert(
        "equipment_sets.json".to_owned(),
        json!({ "mod_set": named(json!(["bronze_med_helmet", "bronze_chainbody"]),
            json!([{ "pieces": 2, "modifiers": [xp(10.0)] }])) })
        .to_string(),
    );
    let c = Content::embedded_with(&[Layer::new("my_mod", &mem)]).unwrap();
    assert_eq!(c.equipment_sets.len(), 1);
    assert_eq!(c.origin(Table::EquipmentSets, "mod_set").unwrap().layer, 1);
    let report = c.validate();
    assert!(report.is_clean(), "{report}");
}

#[test]
fn a_valid_named_set_validates_clean() {
    let two = json!(["bronze_med_helmet", "bronze_chainbody", "bronze_platelegs"]);
    let rows = json!([
        { "pieces": 2, "modifiers": [xp(5.0)] },
        { "pieces": 3, "modifiers": [{ "kind": "yield", "skill": "mining", "value": 5 }] },
    ]);
    let (errors, warnings) = check(named(two, rows));
    assert!(
        errors.is_empty() && warnings.is_empty(),
        "{errors:?} {warnings:?}"
    );
}

#[test]
fn selector_rules() {
    let rows = json!([{ "pieces": 1, "modifiers": [xp(1.0)] }]);
    let (e, _) = check(named(json!(["no_such_item"]), rows.clone()));
    assert!(has(&e, "unknown equipment item `no_such_item`"), "{e:?}");

    let (e, _) = check(json!({ "name": "n", "selector": {}, "thresholds": rows }));
    assert!(has(&e, "needs `items` or `tags`"), "{e:?}");

    let both = json!({ "name": "n", "selector": { "items": ["bronze_med_helmet"], "tags": ["x"] }, "thresholds": rows });
    let (e, _) = check(both);
    assert!(has(&e, "either `items` or `tags`, not both"), "{e:?}");
}

#[test]
fn threshold_rules() {
    let helm = json!(["bronze_med_helmet", "bronze_chainbody", "bronze_platelegs"]);
    let m = json!([xp(1.0)]);

    let (e, _) = check(named(helm.clone(), json!([])));
    assert!(has(&e, "at least one threshold"), "{e:?}");

    let (e, _) = check(named(
        helm.clone(),
        json!([{ "pieces": 0, "modifiers": m }]),
    ));
    assert!(has(&e, "pieces must be at least 1"), "{e:?}");

    let rows = json!([{ "pieces": 2, "modifiers": m }, { "pieces": 2, "modifiers": m }]);
    let (e, _) = check(named(helm.clone(), rows));
    assert!(has(&e, "must increase strictly"), "{e:?}");

    let (e, _) = check(named(
        helm.clone(),
        json!([{ "pieces": 1, "modifiers": [] }]),
    ));
    assert!(has(&e, "at least one modifier"), "{e:?}");

    let (e, _) = check(named(helm, json!([{ "pieces": 4, "modifiers": m }])));
    assert!(
        has(&e, "needs 4 pieces but the selector matches at most 3"),
        "{e:?}"
    );
}

#[test]
fn capacity_counts_slots_and_weapon_styles() {
    let m = json!([xp(1.0)]);
    // Two helmets share one slot: at most one piece can be worn.
    let helmets = json!(["bronze_med_helmet", "iron_med_helmet"]);
    let (e, _) = check(named(helmets, json!([{ "pieces": 2, "modifiers": m }])));
    assert!(has(&e, "matches at most 1"), "{e:?}");
    // Weapons of different styles go to different positions; two of one style do not.
    let styles = json!(["bronze_dagger", "bronze_warhammer"]);
    let (e, _) = check(named(styles, json!([{ "pieces": 2, "modifiers": m }])));
    assert!(e.is_empty(), "{e:?}");
    let same = json!(["bronze_dagger", "bronze_sword"]);
    let (e, _) = check(named(same, json!([{ "pieces": 2, "modifiers": m }])));
    assert!(has(&e, "matches at most 1"), "{e:?}");
}

#[test]
fn rows_reuse_the_modifier_rules() {
    let item = json!(["bronze_med_helmet"]);
    let bad_skill =
        json!([{ "pieces": 1, "modifiers": [{ "kind": "xp", "skill": "juggling", "value": 1 }] }]);
    let (e, _) = check(named(item.clone(), bad_skill));
    assert!(has(&e, "unknown skill `juggling`"), "{e:?}");

    let scaled = json!([{ "pieces": 1, "modifiers": [{ "kind": "xp", "base": 1, "max": 5 }] }]);
    let (e, _) = check(named(item.clone(), scaled));
    assert!(has(&e, "only valid on a heirloom"), "{e:?}");

    let dup = json!([{ "pieces": 1, "modifiers": [xp(1.0), xp(2.0)] }]);
    let (e, _) = check(named(item, dup));
    assert!(has(&e, "duplicate modifier"), "{e:?}");
}

#[test]
fn requires_is_checked_by_the_requirement_rules() {
    let mut v = named(
        json!(["bronze_med_helmet"]),
        json!([{ "pieces": 1, "modifiers": [xp(1.0)] }]),
    );
    v["requires"] = json!({ "skill_level": { "skill": "juggling", "level": 2 } });
    let (e, _) = check(v);
    assert!(has(&e, "juggling"), "{e:?}");
}

fn tagged() -> Content {
    let mut c = base();
    let mut it = c.equipment.values_mut();
    it.next().unwrap().tags = vec!["alpha".to_owned()];
    it.next().unwrap().tags = vec!["beta".to_owned()];
    c
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "test helper: callers build the JSON inline"
)]
fn tag_set(tags: Value) -> Value {
    json!({ "name": "n", "selector": { "tags": tags },
        "thresholds": [{ "pieces": 1, "modifiers": [xp(1.0)] }] })
}

#[test]
fn a_tag_selector_matches_by_tags_and_warns_when_nothing_carries_them() {
    let (e, w) = check_in(tagged(), tag_set(json!(["alpha"])));
    assert!(e.is_empty() && w.is_empty(), "{e:?} {w:?}");

    let (e, w) = check_in(tagged(), tag_set(json!(["gamma"])));
    assert!(e.is_empty(), "{e:?}");
    assert!(has(&w, "no item carries the tag `gamma`"), "{w:?}");

    let (e, w) = check_in(tagged(), tag_set(json!(["alpha", "beta"])));
    assert!(e.is_empty(), "{e:?}");
    assert!(has(&w, "no item carries all of these tags"), "{w:?}");
}

#[test]
fn stacking_specific_warnings() {
    let items = json!(["bronze_med_helmet", "bronze_chainbody", "bronze_platelegs"]);
    let repeated = json!([
        { "pieces": 1, "modifiers": [xp(5.0)] },
        { "pieces": 2, "modifiers": [xp(5.0)] },
    ]);
    let (e, w) = check(named(items.clone(), repeated.clone()));
    assert!(e.is_empty(), "{e:?}");
    assert!(has(&w, "would apply twice"), "{w:?}");

    // The same rows in `highest` mode are fine.
    let mut v = named(items.clone(), repeated);
    v["stacking"] = json!("highest");
    let (e, w) = check(v);
    assert!(e.is_empty() && w.is_empty(), "{e:?} {w:?}");

    let dropped = json!([
        { "pieces": 1, "modifiers": [xp(5.0)] },
        { "pieces": 2, "modifiers": [{ "kind": "yield", "skill": "mining", "value": 5 }] },
    ]);
    let mut v = named(items, dropped);
    v["stacking"] = json!("highest");
    let (e, w) = check(v);
    assert!(e.is_empty(), "{e:?}");
    assert!(has(&w, "drops `Xp`"), "{w:?}");
}

#[test]
fn an_entry_requirement_can_point_at_a_set() {
    let mut c = base();
    c.equipment_sets.insert(
        "test_set".to_owned(),
        set(named(
            json!(["bronze_med_helmet"]),
            json!([{ "pieces": 1, "modifiers": [xp(1.0)] }]),
        )),
    );
    let quest = c.quests.values_mut().next().unwrap();
    quest.requires = serde_json::from_value(
        json!({ "entry": { "table": "equipment_sets", "key": "test_set" } }),
    )
    .unwrap();
    assert!(c.validate().is_ok());
    let quest = c.quests.values_mut().next().unwrap();
    quest.requires =
        serde_json::from_value(json!({ "entry": { "table": "equipment_sets", "key": "gone" } }))
            .unwrap();
    assert!(!c.validate().is_ok());
}
