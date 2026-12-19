//! Gear boosts: the modifier vocabulary, folding of the legacy `*_efficiency` fields and validator rule V20.

mod common;

use if_content::{
    CombatStat, Content, EquipmentData, GearModifier, ModifierKind, ModifierOp, ModifierValue,
    SkillId,
};
use serde_json::json;

fn modifier(v: serde_json::Value) -> Result<GearModifier, serde_json::Error> {
    serde_json::from_value(v)
}

fn base() -> Content {
    common::android_base()
}

#[test]
fn a_modifier_has_a_value_or_a_base_max_pair() {
    let fixed = modifier(json!({ "kind": "xp", "skill": "mining", "value": 5 })).unwrap();
    assert_eq!(fixed.kind, ModifierKind::Xp);
    assert_eq!(fixed.skill.as_ref().map(SkillId::as_str), Some("mining"));
    assert_eq!(fixed.value, ModifierValue::Fixed(5.0));
    assert_eq!(fixed.effective_op(), Some(ModifierOp::Add));

    let scaled = modifier(json!({ "kind": "tool_efficiency", "base": 1.25, "max": 5.25 })).unwrap();
    assert_eq!(
        scaled.value,
        ModifierValue::Scaled {
            base: 1.25,
            max: 5.25
        }
    );
    assert_eq!(scaled.effective_op(), Some(ModifierOp::Mul));

    for bad in [
        json!({ "kind": "xp" }),
        json!({ "kind": "xp", "value": 1, "base": 1, "max": 2 }),
        json!({ "kind": "xp", "base": 1 }),
        json!({ "kind": "xp", "max": 1 }),
    ] {
        assert!(modifier(bad.clone()).is_err(), "{bad}");
    }
}

#[test]
fn kinds_and_ops_are_closed() {
    assert!(modifier(json!({ "kind": "speed", "value": 1 })).is_err());
    assert!(modifier(json!({ "kind": "xp", "op": "pow", "value": 1 })).is_err());
    assert_eq!(ModifierKind::ALL.len(), 20);
    let defaults: Vec<_> = ModifierKind::ALL
        .into_iter()
        .filter(|k| k.default_op().is_some())
        .collect();
    assert_eq!(
        defaults,
        [
            ModifierKind::Xp,
            ModifierKind::Yield,
            ModifierKind::Coins,
            ModifierKind::ToolEfficiency
        ]
    );
}

#[test]
fn modifiers_serialize_back_in_their_own_shape() {
    for v in [
        json!({ "kind": "combat_stat", "stat": "attack_bonus", "op": "add", "value": 4.0 }),
        json!({ "kind": "tool_efficiency", "skill": "mining", "base": 1.25, "max": 5.25 }),
    ] {
        assert_eq!(
            serde_json::to_value(modifier(v.clone()).unwrap()).unwrap(),
            v
        );
    }
    let m = modifier(
        json!({ "kind": "combat_stat", "stat": "magic_damage_bonus", "op": "add", "value": 1 }),
    );
    assert_eq!(m.unwrap().stat, Some(CombatStat::MagicDamageBonus));
}

fn legacy_efficiencies(e: &EquipmentData) -> Vec<(&'static str, f32)> {
    [
        ("mining", e.mining_efficiency),
        ("woodcutting", e.woodcutting_efficiency),
        ("fishing", e.fishing_efficiency),
        ("farming", e.farming_efficiency),
        ("smithing", e.smithing_efficiency),
        ("firemaking", e.firemaking_efficiency),
        ("agility", e.agility_efficiency),
        ("cooking", e.cooking_efficiency),
        ("thieving", e.thieving_efficiency),
    ]
    .into_iter()
    .filter_map(|(s, v)| v.map(|v| (s, v)))
    .collect()
}

#[test]
fn legacy_efficiency_fields_fold_into_modifiers() {
    let c = base();
    let mut tools = 0;
    for (key, e) in &c.equipment {
        let legacy = legacy_efficiencies(e);
        let folded: Vec<_> = e
            .modifiers
            .iter()
            .filter(|m| m.kind == ModifierKind::ToolEfficiency)
            .collect();
        assert_eq!(folded.len(), legacy.len(), "{key}");
        for ((skill, max), m) in legacy.iter().zip(&folded) {
            tools += 1;
            assert_eq!(m.skill.as_ref().map(SkillId::as_str), Some(*skill), "{key}");
            assert_eq!(m.op, None, "{key}");
            match (e.heirloom_skill.is_some(), m.value) {
                (false, ModifierValue::Fixed(v)) => assert_eq!(v, f64::from(*max), "{key}"),
                (true, ModifierValue::Scaled { base, max: m_max }) => {
                    let start = e.heirloom_base.as_ref().map_or(1.0, |b| b.efficiency);
                    assert_eq!((base, m_max), (f64::from(start), f64::from(*max)), "{key}");
                }
                (heirloom, value) => panic!("{key}: heirloom={heirloom} but {value:?}"),
            }
        }
    }
    assert!(tools > 50, "only {tools} tool efficiencies folded");
}

#[test]
fn the_heirloom_pickaxe_scales_from_1_25_to_5_25() {
    let c = base();
    let pickaxe = &c.equipment["heirloom_pickaxe"];
    assert_eq!(pickaxe.modifiers.len(), 1);
    let m = &pickaxe.modifiers[0];
    assert_eq!(m.skill.as_ref().map(SkillId::as_str), Some("mining"));
    assert_eq!(
        m.value,
        ModifierValue::Scaled {
            base: 1.25,
            max: 5.25
        }
    );
}

#[test]
fn legacy_fields_are_not_written_back() {
    let c = base();
    let json = serde_json::to_value(&c.equipment["heirloom_pickaxe"]).unwrap();
    assert!(json.get("mining_efficiency").is_none());
    assert!(json["modifiers"].is_array());
}

/// Replaces the modifiers of the first non-heirloom item and returns the errors of the base validator.
fn errors_with(modifiers: serde_json::Value) -> Vec<String> {
    let mut c = base();
    let item = c
        .equipment
        .values_mut()
        .find(|e| e.heirloom_skill.is_none() && e.modifiers.is_empty())
        .unwrap();
    item.modifiers = serde_json::from_value(modifiers).unwrap();
    c.validate().errors.into_iter().map(|e| e.message).collect()
}

fn has(errors: &[String], needle: &str) -> bool {
    errors.iter().any(|m| m.contains(needle))
}

#[test]
fn valid_gear_modifiers_pass() {
    let ok = json!([
        { "kind": "xp", "skill": "mining", "value": 5 },
        { "kind": "xp", "skill": "mining", "op": "mul", "value": 1.1 },
        { "kind": "xp", "value": -10 },
        { "kind": "sell_price", "op": "add", "value": 3 },
        { "kind": "combat_stat", "stat": "attack_bonus", "op": "add", "value": 4 },
        { "kind": "damage_taken", "op": "mul", "value": 0.95 },
    ]);
    assert_eq!(errors_with(ok), Vec::<String>::new());
}

#[test]
fn gear_modifier_rules_reject_mistakes() {
    let dup = errors_with(json!([
        { "kind": "xp", "skill": "mining", "value": 5 },
        { "kind": "xp", "skill": "mining", "op": "add", "value": 7 },
    ]));
    assert!(has(&dup, "duplicate modifier"), "{dup:?}");

    let no_op = errors_with(json!([{ "kind": "sell_price", "value": 3 }]));
    assert!(has(&no_op, "no default `op`"), "{no_op:?}");

    let stat_missing = errors_with(json!([{ "kind": "combat_stat", "op": "add", "value": 1 }]));
    assert!(has(&stat_missing, "needs a `stat`"), "{stat_missing:?}");

    let scoped = errors_with(json!([
        { "kind": "combat_stat", "skill": "attack", "stat": "attack_bonus", "op": "add", "value": 1 }
    ]));
    assert!(has(&scoped, "cannot be skill-scoped"), "{scoped:?}");

    let stray = errors_with(json!([{ "kind": "xp", "stat": "attack_bonus", "value": 1 }]));
    assert!(has(&stray, "only valid on a `combat_stat`"), "{stray:?}");

    let skill = errors_with(json!([{ "kind": "xp", "skill": "juggling", "value": 1 }]));
    assert!(has(&skill, "unknown skill `juggling`"), "{skill:?}");

    for value in [json!(5000), json!(-5000)] {
        let range = errors_with(json!([{ "kind": "xp", "value": value }]));
        assert!(has(&range, "outside the allowed range"), "{range:?}");
    }
    let factor = errors_with(json!([{ "kind": "damage_dealt", "op": "mul", "value": 0 }]));
    assert!(has(&factor, "outside the allowed range"), "{factor:?}");

    let scaled = errors_with(json!([{ "kind": "xp", "base": 1, "max": 5 }]));
    assert!(has(&scaled, "only valid on a heirloom"), "{scaled:?}");
}

#[test]
fn heirloom_base_above_max_is_a_warning_not_an_error() {
    let mut c = base();
    let (key, item) = c
        .equipment
        .iter_mut()
        .find(|(_, e)| e.heirloom_skill.is_some() && !e.modifiers.is_empty())
        .unwrap();
    let key = key.clone();
    item.modifiers[0].value = ModifierValue::Scaled {
        base: 9.0,
        max: 2.0,
    };
    if let Some(b) = item.heirloom_base.as_mut() {
        b.attack_bonus = item.attack_bonus + 1;
    }
    let report = c.validate();
    assert!(report.is_ok(), "{report}");
    let warnings: Vec<_> = report
        .warnings
        .iter()
        .filter(|w| w.key.starts_with(key.as_str()))
        .map(|w| w.message.as_str())
        .collect();
    assert!(
        warnings.contains(&"heirloom `base` exceeds `max`"),
        "{warnings:?}"
    );
    assert!(
        warnings.contains(&"heirloom_base `attack_bonus` exceeds the maximum stat"),
        "{warnings:?}"
    );
}
