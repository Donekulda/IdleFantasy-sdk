//! The closed `EquipSlot` vocabulary of `equipment.json`.

mod common;

use std::collections::BTreeSet;

use if_content::{Content, EquipSlot, EquipmentData};
use serde_json::json;

fn item(slot: &str) -> Result<EquipmentData, serde_json::Error> {
    serde_json::from_value(json!({ "name": "x", "display_name": "X", "slot": slot }))
}

#[test]
fn every_slot_key_round_trips_and_is_unique() {
    let mut seen = BTreeSet::new();
    for slot in EquipSlot::ALL {
        let key = slot.key();
        assert!(seen.insert(key), "duplicate key {key}");
        assert_eq!(item(key).unwrap().slot, slot, "{key}");
        assert_eq!(serde_json::to_value(slot).unwrap(), json!(key));
    }
    assert_eq!(seen.len(), 19);
}

#[test]
fn an_unknown_slot_is_a_parse_error() {
    let err = item("backpack").unwrap_err().to_string();
    assert!(err.contains("unknown variant `backpack`"), "{err}");
}

#[test]
fn the_shipped_content_uses_exactly_the_closed_vocabulary() {
    let c = common::android_base();
    assert_eq!(c.equipment.len(), 444);
    let used: BTreeSet<EquipSlot> = c.equipment.values().map(|e| e.slot).collect();
    assert_eq!(used, EquipSlot::ALL.into_iter().collect());
}
