//! The closed `CombatStyle` and `MercenaryStyle` vocabularies.

mod common;

use std::collections::BTreeSet;

use if_content::{CombatStyle, Content, EquipmentData, MercenaryStyle};
use serde_json::json;

fn item(style: &str) -> Result<EquipmentData, serde_json::Error> {
    serde_json::from_value(
        json!({ "name": "x", "display_name": "X", "slot": "weapon", "combat_style": style }),
    )
}

#[test]
fn every_style_key_round_trips() {
    for style in CombatStyle::ALL {
        assert_eq!(item(style.key()).unwrap().combat_style, Some(style));
        assert_eq!(serde_json::to_value(style).unwrap(), json!(style.key()));
    }
}

#[test]
fn an_unknown_style_is_a_parse_error() {
    let err = item("melee").unwrap_err().to_string();
    assert!(err.contains("unknown variant `melee`"), "{err}");
}

#[test]
fn the_shipped_content_uses_exactly_the_closed_vocabularies() {
    let c = common::android_base();
    let used: BTreeSet<CombatStyle> = c
        .equipment
        .values()
        .filter_map(|e| e.combat_style)
        .collect();
    assert_eq!(used, CombatStyle::ALL.into_iter().collect());
    let merc: BTreeSet<MercenaryStyle> = c.mercenaries.iter().map(|m| m.combat_style).collect();
    assert_eq!(
        merc,
        [
            MercenaryStyle::Melee,
            MercenaryStyle::Ranged,
            MercenaryStyle::Magic
        ]
        .into()
    );
}
