//! The variables that set the inventory and pouch limits and the clock kinds.

mod common;

use common::Mem;
use if_content::{Content, ItemId, Layer};
use if_core::active::ActiveError;
use if_core::state::{GameState, Limits, StateError};
use if_core::time::{ClockKind, ClockVars, Timestamp};
use serde_json::{Value, json};

fn content(file: Value) -> Content {
    let layer = Mem::default()
        .with("layer.json", json!({ "name": "test" }))
        .with("variables.json", file);
    Content::embedded_with(&[Layer::new("test", &layer)]).unwrap()
}

fn int(name: &str, value: u32) -> Content {
    content(json!({ "int": { name: { "value": value, "doc": "test" } } }))
}

fn state() -> GameState {
    GameState::new(7, Timestamp(0))
}

fn id(item: &str) -> ItemId {
    ItemId::from(item)
}

#[test]
fn the_shipped_limits_are_the_defaults() {
    assert_eq!(
        Limits::from_content(&Content::embedded().unwrap()),
        Limits::default()
    );
}

#[test]
fn inventory_slots_come_from_content_and_a_save_may_override_them() {
    let c = int("inventory_slots", 1);
    let mut s = state();
    s.add_item(&c, &id("iron_ore"), 1).unwrap();
    assert_eq!(
        s.add_item(&c, &id("copper_ore"), 1),
        Err(StateError::InventoryFull { capacity: 1 })
    );
    s.set_inventory_capacity(Some(2));
    assert_eq!(s.add_item(&c, &id("copper_ore"), 1), Ok(1));
}

#[test]
fn a_stack_stops_at_max_stack_and_keeps_what_is_above_a_lowered_one() {
    let mut s = state();
    assert_eq!(
        s.add_item(&int("max_stack", 10), &id("iron_ore"), 15),
        Ok(10)
    );
    assert_eq!(s.add_item(&int("max_stack", 4), &id("iron_ore"), 1), Ok(0));
    assert_eq!(s.inventory().count("iron_ore"), 10);
}

#[test]
fn pouch_size_and_stack_come_from_content() {
    let c = content(json!({ "int": {
        "pouch_slots": { "value": 2, "doc": "test" },
        "pouch_stack": { "value": 3, "doc": "test" },
    } }));
    let potion = id("attack_potion");
    let mut s = state();
    s.add_item(&c, &potion, 10).unwrap();
    assert_eq!(
        s.pouch_put(&c, 0, &potion, 4),
        Err(ActiveError::PouchStackFull { max: 3 })
    );
    s.pouch_put(&c, 1, &potion, 3).unwrap();
    assert_eq!(
        s.pouch_put(&c, 2, &potion, 1),
        Err(ActiveError::NoSuchPouchSlot { slot: 2 })
    );
    s.pouch_clear(1).unwrap();
    assert_eq!(s.inventory().count("attack_potion"), 10);
}

#[test]
fn clock_kinds_come_from_content() {
    let c = content(json!({ "string": {
        "clock_daily_quests": { "value": "game", "doc": "test" },
    } }));
    let kinds = ClockVars::from_content(&c).kinds;
    assert_eq!(kinds.daily_quests, ClockKind::Game);
    assert_eq!(kinds.weekly_quests, ClockKind::Real);
}
