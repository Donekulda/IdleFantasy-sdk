//! The closed `PrestigeEffect` set and the prestige node validator rules.

use std::collections::BTreeSet;

use if_content::{Content, PrestigeEffect, PrestigeNodeData};
use serde_json::json;

fn node(effect: &str) -> Result<PrestigeNodeData, serde_json::Error> {
    serde_json::from_value(json!({ "id": "n", "cost": 1, "effect": effect, "value": 5.0 }))
}

#[test]
fn every_effect_key_round_trips_and_is_unique() {
    let mut seen = BTreeSet::new();
    for effect in PrestigeEffect::ALL {
        let key = effect.key();
        assert!(seen.insert(key), "duplicate key {key}");
        assert_eq!(node(key).unwrap().effect, effect, "{key}");
        assert_eq!(serde_json::to_value(effect).unwrap(), json!(key));
    }
    assert_eq!(seen.len(), 31);
}

#[test]
fn an_unknown_effect_is_a_parse_error() {
    let err = node("xp_percent").unwrap_err().to_string();
    assert!(err.contains("unknown variant `xp_percent`"), "{err}");
}

#[test]
fn shipped_prestige_effects_are_all_known() {
    // Parsing the embedded content already proves this; the count guards against an empty table.
    let c = Content::embedded().unwrap();
    let nodes: usize = c
        .prestige_trees
        .values()
        .flat_map(|t| &t.paths)
        .map(|p| p.nodes.len())
        .sum();
    assert_eq!(nodes, 325);
}

fn messages(c: &Content) -> Vec<String> {
    c.validate().errors.into_iter().map(|e| e.message).collect()
}

#[test]
fn unlock_recipe_needs_an_unlock_and_only_it_may_have_one() {
    let mut c = Content::embedded().unwrap();
    let tree = c.prestige_trees.values_mut().next().unwrap();
    let first = &mut tree.paths[0].nodes[0];
    assert_ne!(first.effect, PrestigeEffect::UnlockRecipe);

    first.effect = PrestigeEffect::UnlockRecipe;
    assert!(messages(&c).iter().any(|m| m.contains("needs an `unlock`")));

    let tree = c.prestige_trees.values_mut().next().unwrap();
    let first = &mut tree.paths[0].nodes[0];
    first.effect = PrestigeEffect::XpPct;
    first.unlock = Some("anything".to_owned());
    assert!(messages(&c).iter().any(|m| m.contains("only valid on")));
}
