//! Heirloom resolve and tool efficiency against the shipped content (parity cases of the two proposals).

mod common;

use std::borrow::Cow;
use std::collections::BTreeMap;

use if_content::{
    CombatStyle, Content, EquipmentData, ItemId, ModifierKind, ModifierValue, SkillId,
};
use if_core::modifiers::heirloom::{
    self, GATE_LEVEL, HeirloomInputs, heirloom_for_skill, owned_heirloom_keys, resolve,
    resolve_all, scale_fraction, xp_cap,
};
use if_core::modifiers::tool::{
    TOOL_TIERS, ToolQuery, craft_duration_efficiency, tier_index, tool_efficiency, tool_modifiers,
};
use if_core::modifiers::{ModifierContext, ModifierScope, ModifierStack, gear_modifiers};
use serde_json::json;

fn content() -> Content {
    common::android_base()
}

type Levels = BTreeMap<SkillId, u32>;
type Xp = BTreeMap<ItemId, u64>;

fn lv(pairs: &[(&str, u32)]) -> Levels {
    pairs.iter().map(|(k, v)| (SkillId::from(*k), *v)).collect()
}

fn xp(pairs: &[(&str, u64)]) -> Xp {
    pairs.iter().map(|(k, v)| (ItemId::from(*k), *v)).collect()
}

fn eff(c: &Content, item: &str, skill: &str, resource: Option<u32>, l: &Levels, x: &Xp) -> f32 {
    tool_efficiency(
        &c.equipment,
        &ToolQuery {
            item: Some(item),
            skill,
            resource_level_required: resource,
            skill_levels: l,
            heirloom_xp: x,
        },
    )
}

#[test]
fn constants_and_levels() {
    assert_eq!(xp_cap(), 13_034_431);
    assert_eq!(GATE_LEVEL, 85);
    assert_eq!(heirloom::level(0).get(), 1);
    assert_eq!(heirloom::level(u64::MAX).get(), 99);
    assert_eq!(scale_fraction(0, 99), 0.0);
    assert_eq!(scale_fraction(xp_cap(), 85), 1.0);
    assert_eq!(scale_fraction(xp_cap(), 99), 1.0);
    assert_eq!(scale_fraction(xp_cap(), 0), scale_fraction(xp_cap(), 1));
    assert_eq!(*TOOL_TIERS.last().unwrap(), GATE_LEVEL);
}

#[test]
fn the_blade_matches_the_android_heirloom_tests() {
    let c = content();
    let blade = &c.equipment["heirloom_blade"];
    let r = resolve(blade, 0, 85);
    assert_eq!((r.attack_bonus, r.strength_bonus), (9, 12));
    let r = resolve(blade, xp_cap(), 85);
    assert_eq!((r.attack_bonus, r.strength_bonus), (128, 143));
    let low = resolve(blade, xp_cap(), 1);
    assert!((9..=12).contains(&low.attack_bonus), "{}", low.attack_bonus);
    assert_eq!(resolve(blade, xp_cap(), 85), resolve(blade, xp_cap(), 99));
    assert_eq!(resolve(blade, u64::MAX, 85), resolve(blade, xp_cap(), 85));
    // level 0 behaves as level 1
    assert_eq!(resolve(blade, xp_cap(), 0), resolve(blade, xp_cap(), 1));
}

#[test]
fn only_present_optional_stats_scale() {
    let c = content();
    let bow = resolve(&c.equipment["heirloom_longbow"], xp_cap(), 85);
    let raw = &c.equipment["heirloom_longbow"];
    assert_eq!(bow.ranged_attack_bonus, raw.ranged_attack_bonus);
    assert_eq!(bow.magic_attack_bonus, None);
    let mid = resolve(raw, 0, 85);
    assert_eq!(mid.ranged_attack_bonus, Some(9)); // item level 1: the base
}

#[test]
fn non_heirlooms_pass_through_without_a_copy() {
    let c = content();
    let pick = &c.equipment["bronze_pickaxe"];
    assert!(matches!(resolve(pick, 99, 99), Cow::Borrowed(_)));
}

#[test]
fn every_scaled_modifier_uses_the_same_factor() {
    let c = content();
    let mut eq: EquipmentData = c.equipment["heirloom_blade"].clone();
    eq.modifiers = serde_json::from_value(json!([
        { "kind": "tool_efficiency", "skill": "attack", "base": 1.0, "max": 3.0 },
        { "kind": "xp", "base": 0.0, "max": 10.0 },
        { "kind": "xp", "skill": "attack", "value": 2 },
    ]))
    .unwrap();
    // item level 50 of 99 at the gate: f = 49/98 = 0.5
    let at = (1..=99)
        .map(|l| if_core::skills::xp::xp_for_level(if_core::skills::xp::Level::new(l)))
        .nth(49)
        .unwrap();
    let r = resolve(&eq, at, 85);
    assert_eq!(r.modifiers[0].value, ModifierValue::Fixed(2.0));
    assert_eq!(r.modifiers[1].value, ModifierValue::Fixed(5.0));
    assert_eq!(r.modifiers[2].value, ModifierValue::Fixed(2.0));
}

#[test]
fn resolve_all_returns_only_the_heirlooms() {
    let c = content();
    let (l, x) = (Levels::new(), Xp::new());
    let all = resolve_all(
        c.equipment.iter(),
        HeirloomInputs {
            levels: &l,
            heirloom_xp: &x,
        },
    );
    assert_eq!(all.len(), 14);
    assert!(
        all.iter()
            .all(|(k, _)| k.starts_with("heirloom_") || *k == "midas_band")
    );
    // defaults: item xp 0, level 1 -> the base stats
    let blade = all.iter().find(|(k, _)| *k == "heirloom_blade").unwrap();
    assert_eq!(blade.1.attack_bonus, 9);
}

#[test]
fn owned_keys_and_the_credited_heirloom() {
    let c = content();
    let inv: BTreeMap<ItemId, u32> = [("heirloom_blade", 1), ("bronze_pickaxe", 1), ("log", 5)]
        .into_iter()
        .map(|(k, v)| (ItemId::from(k), v))
        .collect();
    let owned = owned_heirloom_keys(c.equipment.iter(), &inv);
    assert_eq!(owned.into_iter().collect::<Vec<_>>(), ["heirloom_blade"]);

    let worn = |keys: &[&str]| -> Vec<(&ItemId, &EquipmentData)> {
        c.equipment
            .iter()
            .filter(|(k, _)| keys.contains(&k.as_str()))
            .collect()
    };
    let e = worn(&["heirloom_blade", "heirloom_pickaxe", "heirloom_greathammer"]);
    assert_eq!(
        heirloom_for_skill(e.iter().copied(), "mining", None),
        Some("heirloom_pickaxe")
    );
    assert_eq!(
        heirloom_for_skill(e.iter().copied(), "attack", Some(CombatStyle::Attack)),
        Some("heirloom_blade")
    );
    assert_eq!(
        heirloom_for_skill(e.iter().copied(), "attack", Some(CombatStyle::Strength)),
        None
    );
    assert_eq!(heirloom_for_skill(e.iter().copied(), "attack", None), None);
    assert_eq!(heirloom_for_skill(e.iter().copied(), "fishing", None), None);
}

#[test]
fn the_tier_table() {
    for (level, tier) in [
        (0, 0),
        (1, 0),
        (14, 0),
        (15, 1),
        (29, 1),
        (30, 2),
        (54, 2),
        (55, 3),
        (69, 3),
        (70, 4),
        (84, 4),
        (85, 5),
        (99, 5),
        (200, 5),
    ] {
        assert_eq!(tier_index(level), tier, "{level}");
    }
}

/// A tool with mining efficiency 2.0 that needs mining 30.
fn tool_content() -> Content {
    let mut c = content();
    let e = c.equipment.get_mut("bronze_pickaxe").unwrap();
    e.modifiers = serde_json::from_value(json!([
        { "kind": "tool_efficiency", "skill": "mining", "value": 2.0 }
    ]))
    .unwrap();
    e.requirements = serde_json::from_value(json!({ "mining": 30 })).unwrap();
    c
}

#[test]
fn the_tier_bonus_follows_the_resource() {
    let c = tool_content();
    let (l, x) = (Levels::new(), Xp::new());
    let at = |r| eff(&c, "bronze_pickaxe", "mining", r, &l, &x);
    assert_eq!(at(None), 2.0);
    assert_eq!(at(Some(1)), 3.0);
    assert_eq!(at(Some(14)), 3.0);
    assert_eq!(at(Some(15)), 2.5);
    assert_eq!(at(Some(30)), 2.0);
    assert_eq!(at(Some(55)), 2.0); // below the resource tier: no penalty
}

#[test]
fn unknown_or_missing_items_and_other_skills_give_one() {
    let c = tool_content();
    let (l, x) = (Levels::new(), Xp::new());
    assert_eq!(eff(&c, "no_such_item", "mining", Some(1), &l, &x), 1.0);
    assert_eq!(eff(&c, "bronze_pickaxe", "fishing", Some(1), &l, &x), 1.0);
    let none = tool_efficiency(
        &c.equipment,
        &ToolQuery {
            item: None,
            skill: "mining",
            resource_level_required: Some(1),
            skill_levels: &l,
            heirloom_xp: &x,
        },
    );
    assert_eq!(none, 1.0);
}

#[test]
fn the_heirloom_pickaxe_takes_its_tier_from_the_wielder() {
    let c = content();
    let x = xp(&[("heirloom_pickaxe", xp_cap())]);
    let at = |skill: u32, resource| {
        eff(
            &c,
            "heirloom_pickaxe",
            "mining",
            resource,
            &lv(&[("mining", skill)]),
            &x,
        )
    };
    assert_eq!(at(85, Some(1)), 11.8125);
    assert_eq!(at(99, Some(70)), 6.5625);
    assert_eq!(at(99, Some(85)), 5.25);
    // skill 1: tier 0, no bonus; the value is the gated lerp
    let f = scale_fraction(xp_cap(), 1);
    assert_eq!(at(1, Some(1)), 1.25 + (5.25 - 1.25) * f);
}

#[test]
fn a_global_tool_entry_gets_no_tier_bonus_and_stays_in_gear_modifiers() {
    let mut c = tool_content();
    let key = c
        .equipment
        .keys()
        .find(|k| *k != "bronze_pickaxe" && c.equipment[*k].modifiers.is_empty())
        .cloned()
        .unwrap();
    c.equipment.get_mut(&key).unwrap().modifiers = serde_json::from_value(json!([
        { "kind": "tool_efficiency", "value": 1.5 }
    ]))
    .unwrap();
    let (l, x) = (Levels::new(), Xp::new());
    assert!(tool_modifiers(&c.equipment, &[key.as_str()], "mining", Some(1), &l, &x).is_empty());
    assert_eq!(eff(&c, key.as_str(), "mining", Some(1), &l, &x), 1.0);
    let kept = gear_modifiers([(key.as_str(), &c.equipment[&key])], Some("mining"));
    assert_eq!(kept.len(), 1);
}

#[test]
fn the_planner_counts_the_tool_once() {
    let mut c = tool_content();
    // a second item carrying a global 1.5
    let ring_key = c
        .equipment
        .keys()
        .find(|k| *k != "bronze_pickaxe" && c.equipment[*k].modifiers.is_empty())
        .cloned()
        .unwrap();
    c.equipment.get_mut(&ring_key).unwrap().modifiers = serde_json::from_value(json!([
        { "kind": "tool_efficiency", "value": 1.5 }
    ]))
    .unwrap();
    let (l, x) = (Levels::new(), Xp::new());
    let equipped = ["bronze_pickaxe", ring_key.as_str()];
    let mut stack = ModifierStack::new();
    for t in tool_modifiers(&c.equipment, &equipped, "mining", Some(1), &l, &x) {
        stack.push(t);
    }
    let items = equipped.iter().map(|k| (*k, &c.equipment[*k]));
    for t in gear_modifiers(items, Some("mining")) {
        stack.push(t);
    }
    let v = stack.resolve(
        ModifierKind::ToolEfficiency,
        &ModifierScope::Skill("mining".into()),
        None,
        &ModifierContext::default(),
    );
    assert_eq!(v.value, 4.5); // 3.0 (tier-adjusted) x 1.5, never 6.0 x 1.5
}

#[test]
fn craft_durations_use_the_recipe_level() {
    let mut c = content();
    let hammer = c.equipment.get_mut("heirloom_hammer").unwrap();
    hammer.heirloom_skill = None;
    hammer.heirloom_base = None;
    hammer.modifiers = serde_json::from_value(json!([
        { "kind": "tool_efficiency", "skill": "smithing", "value": 2.0 }
    ]))
    .unwrap();
    hammer.requirements = serde_json::from_value(json!({ "smithing": 30 })).unwrap();
    let (l, x) = (Levels::new(), Xp::new());
    let craft =
        |skill: &str, key: &str, eq: &[&str]| craft_duration_efficiency(&c, skill, key, eq, &l, &x);
    assert_eq!(craft("smithing", "bronze_bar", &["heirloom_hammer"]), 3.0);
    assert_eq!(
        craft("smithing", "no_such_recipe", &["heirloom_hammer"]),
        1.0
    );
    assert_eq!(craft("fletching", "bronze_bar", &["heirloom_hammer"]), 1.0);
    assert_eq!(craft("smithing", "bronze_bar", &[]), 1.0);
    assert_eq!(
        craft("firemaking", "log", &["heirloom_tinderbox"]),
        1.0 * eff(&c, "heirloom_tinderbox", "firemaking", Some(1), &l, &x)
    );
}
