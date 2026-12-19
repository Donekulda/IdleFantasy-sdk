//! `GameState`: skills, inventory, equipment and coins, checked against the shipped content.

mod common;

use if_content::{CombatStyle, Content, ItemId, RequirementState, SkillId};
use if_core::error::CommandError;
use if_core::state::{GameState, LoadoutSlot, MAX_STACK, Resource, StateError};
use if_core::time::Timestamp;

fn content() -> Content {
    common::android_base()
}

fn id(item: &str) -> ItemId {
    ItemId::from(item)
}

fn skill(s: &str) -> SkillId {
    SkillId::from(s)
}

fn state() -> GameState {
    GameState::new(7, Timestamp(1_000))
}

fn with_items(c: &Content, items: &[&str]) -> GameState {
    let mut s = state();
    for item in items {
        s.add_item(c, &id(item), 1).unwrap();
    }
    s
}

#[test]
fn a_new_game_starts_at_level_one_with_nothing() {
    let s = state();
    assert_eq!(s.coins(), 0);
    assert_eq!(s.skills().level(&skill("mining")).get(), 1);
    assert_eq!(s.total_level(), 23);
    assert_eq!(s.combat_level(), 1);
    assert_eq!(s.rng().master_seed(), 7);
    assert_eq!(s.stamps().current, Timestamp(1_000));
}

#[test]
fn xp_raises_the_derived_level() {
    let mut s = state();
    let up = s.grant_xp(&skill("mining"), 13_034_431).unwrap();
    assert_eq!((up.before.get(), up.after.get()), (1, 99));
    assert_eq!(s.skills().xp(&skill("mining")), 13_034_431);
    s.grant_xp(&skill("mining"), u64::MAX).unwrap();
    assert_eq!(s.skills().xp(&skill("mining")), u64::MAX, "saturates");
    assert_eq!(
        s.grant_xp(&skill("juggling"), 1),
        Err(StateError::UnknownSkill {
            skill: skill("juggling")
        })
    );
}

#[test]
fn combat_level_follows_the_android_formula() {
    let mut s = state();
    for name in ["attack", "strength", "defense", "hitpoints"] {
        s.grant_xp(&skill(name), 13_034_431).unwrap();
    }
    assert_eq!(s.combat_level(), 113);
}

#[test]
fn coins_are_spent_only_when_there_are_enough() {
    let mut s = state();
    s.earn_coins(100);
    assert_eq!(
        s.spend_coins(101),
        Err(StateError::NotEnough {
            what: Resource::Coins,
            need: 101,
            have: 100
        })
    );
    s.spend_coins(40).unwrap();
    assert_eq!(s.coins(), 60);
    s.earn_coins(u64::MAX);
    assert_eq!(s.coins(), u64::MAX);
}

#[test]
fn items_stack_up_to_the_limit_and_never_below_zero() {
    let c = content();
    let mut s = state();
    assert_eq!(s.add_item(&c, &id("iron_ore"), 5), Ok(5));
    assert_eq!(s.add_item(&c, &id("iron_ore"), u32::MAX), Ok(MAX_STACK - 5));
    assert_eq!(s.inventory().count("iron_ore"), MAX_STACK);
    s.remove_item(&c, &id("iron_ore"), MAX_STACK - 2).unwrap();
    assert_eq!(
        s.remove_item(&c, &id("iron_ore"), 3),
        Err(StateError::NotEnough {
            what: Resource::Item(id("iron_ore")),
            need: 3,
            have: 2
        })
    );
    s.remove_item(&c, &id("iron_ore"), 2).unwrap();
    assert_eq!(s.inventory().iter().count(), 0, "an empty stack is gone");
    assert_eq!(
        s.add_item(&c, &id("moon_cheese"), 1),
        Err(StateError::UnknownItem {
            item: id("moon_cheese")
        })
    );
}

#[test]
fn a_full_inventory_refuses_a_new_stack_but_not_more_of_an_old_one() {
    let c = content();
    let mut s = state();
    s.set_inventory_capacity(Some(1));
    s.add_item(&c, &id("iron_ore"), 1).unwrap();
    assert_eq!(
        s.add_item(&c, &id("copper_ore"), 1),
        Err(StateError::InventoryFull { capacity: 1 })
    );
    assert_eq!(s.add_item(&c, &id("iron_ore"), 1), Ok(1));
}

#[test]
fn equip_checks_ownership_slot_style_and_requirements() {
    let c = content();
    let mut s = with_items(&c, &["iron_sword", "bronze_sword"]);
    assert_eq!(
        s.equip(&c, LoadoutSlot::WeaponAttack, &id("steel_sword")),
        Err(StateError::NotOwned {
            item: id("steel_sword")
        })
    );
    for slot in [LoadoutSlot::Head, LoadoutSlot::WeaponStrength] {
        assert_eq!(
            s.equip(&c, slot, &id("bronze_sword")),
            Err(StateError::WrongSlot {
                item: id("bronze_sword"),
                slot
            })
        );
    }
    let refused = s.equip(&c, LoadoutSlot::WeaponAttack, &id("iron_sword"));
    let Err(StateError::RequirementNotMet { explanation, .. }) = refused else {
        panic!("{refused:?}");
    };
    assert!(!explanation.passed);
    assert!(s.equipment().item(LoadoutSlot::WeaponAttack).is_none());

    s.grant_xp(&skill("attack"), 1_154).unwrap();
    assert_eq!(s.skill_level(&skill("attack")), 10);
    s.equip(&c, LoadoutSlot::WeaponAttack, &id("iron_sword"))
        .unwrap();
    assert_eq!(
        s.equipment().item(LoadoutSlot::WeaponAttack),
        Some(&id("iron_sword"))
    );
}

#[test]
fn equipping_keeps_the_item_counted_and_unequipping_changes_nothing_else() {
    let c = content();
    let mut s = with_items(&c, &["bronze_sword"]);
    let before = s.clone();
    s.equip(&c, LoadoutSlot::WeaponAttack, &id("bronze_sword"))
        .unwrap();
    assert_eq!(s.inventory().count("bronze_sword"), 1);
    s.unequip(LoadoutSlot::WeaponAttack);
    assert_eq!(s, before);
}

#[test]
fn a_two_handed_weapon_and_a_shield_push_each_other_out() {
    let c = content();
    let mut s = with_items(
        &c,
        &[
            "bronze_2h_sword",
            "bronze_kiteshield",
            "shortbow",
            "bronze_sword",
        ],
    );
    let shield = id("bronze_kiteshield");
    s.equip(&c, LoadoutSlot::Shield, &shield).unwrap();
    let cleared = s
        .equip(&c, LoadoutSlot::WeaponAttack, &id("bronze_2h_sword"))
        .unwrap();
    assert_eq!(cleared, [LoadoutSlot::Shield]);

    let cleared = s.equip(&c, LoadoutSlot::Shield, &shield).unwrap();
    assert_eq!(cleared, [LoadoutSlot::WeaponAttack]);

    // Only the active (first filled) weapon position matters; a two-handed bow in another style stays.
    s.equip(&c, LoadoutSlot::WeaponAttack, &id("bronze_sword"))
        .unwrap();
    s.equip(&c, LoadoutSlot::WeaponRanged, &id("shortbow"))
        .unwrap();
    assert_eq!(s.equip(&c, LoadoutSlot::Shield, &shield).unwrap(), []);
    assert!(s.equipment().item(LoadoutSlot::WeaponRanged).is_some());
}

#[test]
fn removing_the_last_copy_unequips_it() {
    let c = content();
    let mut s = with_items(&c, &["bronze_sword"]);
    s.equip(&c, LoadoutSlot::WeaponAttack, &id("bronze_sword"))
        .unwrap();
    assert_eq!(
        s.remove_item(&c, &id("bronze_sword"), 1),
        Ok(vec![LoadoutSlot::WeaponAttack])
    );
    assert!(s.equipment().item(LoadoutSlot::WeaponAttack).is_none());
}

#[test]
fn slots_map_to_item_kinds_and_weapon_styles() {
    use if_content::EquipSlot;
    assert_eq!(LoadoutSlot::ALL.len(), 22);
    assert_eq!(LoadoutSlot::WeaponMagic.item_slot(), EquipSlot::Weapon);
    assert_eq!(LoadoutSlot::WeaponMagic.style(), Some(CombatStyle::Magic));
    assert_eq!(LoadoutSlot::Head.style(), None);
    for kind in EquipSlot::ALL {
        assert!(
            LoadoutSlot::ALL.iter().any(|s| s.item_slot() == kind),
            "{kind:?}"
        );
    }
}

#[test]
fn a_state_round_trips_and_errors_fold_into_command_errors() {
    let c = content();
    let mut s = with_items(&c, &["bronze_sword"]);
    s.equip(&c, LoadoutSlot::WeaponAttack, &id("bronze_sword"))
        .unwrap();
    s.earn_coins(5);
    let json = serde_json::to_string(&s).unwrap();
    assert_eq!(serde_json::from_str::<GameState>(&json).unwrap(), s);
    let err: CommandError = StateError::InventoryFull { capacity: 1 }.into();
    assert!(matches!(err, CommandError::State(_)));
}

#[test]
fn a_base_item_is_one_stack_whether_its_namespace_is_written_or_not() {
    let c = content();
    let mut s = state();
    s.add_item(&c, &id("iron_sword"), 1).unwrap();
    s.add_item(&c, &id("android_base:iron_sword"), 1).unwrap();
    assert_eq!(s.inventory().count("iron_sword"), 2);
    assert_eq!(s.inventory().iter().count(), 1);
    s.add_item(&c, &id("android_base:bronze_sword"), 1).unwrap();
    s.equip(
        &c,
        LoadoutSlot::WeaponAttack,
        &id("android_base:bronze_sword"),
    )
    .unwrap();
    assert!(
        s.equipment()
            .iter()
            .any(|(_, item)| item.as_str() == "bronze_sword")
    );
    s.remove_item(&c, &id("android_base:iron_sword"), 2)
        .unwrap();
    assert_eq!(s.inventory().count("iron_sword"), 0);
}
