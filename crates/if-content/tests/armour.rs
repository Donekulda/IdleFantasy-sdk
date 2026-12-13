//! Validator rules V24 (armour recipes make wearable armour of their style) and V25 (armour materials can be obtained),
//! the content half of Android `LightArmorTest` (`inspiration/android` @ `acb5e303`).

mod common;

use if_content::{CombatStyle, Content, EquipSlot};

fn base() -> Content {
    common::android_base()
}

fn recipe_keys(c: &Content, kind: &str) -> Vec<String> {
    c.crafting_recipes
        .iter()
        .filter(|(_, r)| r.kind == kind)
        .map(|(k, _)| k.to_string())
        .collect()
}

fn errors(c: &Content) -> Vec<String> {
    c.validate().errors.into_iter().map(|e| e.message).collect()
}

fn warnings(c: &Content) -> Vec<String> {
    c.validate()
        .warnings
        .into_iter()
        .map(|e| e.message)
        .collect()
}

fn has(messages: &[String], needle: &str) -> bool {
    messages.iter().any(|m| m.contains(needle))
}

#[test]
fn shipped_armour_has_seven_tiers_of_four_pieces_for_two_styles() {
    let c = base();
    assert_eq!(recipe_keys(&c, "ranged_armour").len(), 28);
    assert_eq!(recipe_keys(&c, "magic_armour").len(), 28);
}

#[test]
fn shipped_content_passes_both_rules() {
    let c = base();
    let report = c.validate();
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
}

#[test]
fn a_recipe_without_an_equipment_entry_is_an_error() {
    let mut c = base();
    let key = recipe_keys(&c, "ranged_armour").remove(0);
    c.equipment.remove(key.as_str());
    assert!(has(
        &errors(&c),
        &format!("armour recipe `{key}` has no equipment entry")
    ));
}

#[test]
fn the_style_slot_and_offence_are_each_checked() {
    let mut c = base();
    let key = recipe_keys(&c, "ranged_armour").remove(0);

    c.equipment.get_mut(key.as_str()).unwrap().combat_style = Some(CombatStyle::Attack);
    assert!(has(&errors(&c), "must have combat_style Ranged"));

    let mut c = base();
    c.equipment.get_mut(key.as_str()).unwrap().slot = EquipSlot::Weapon;
    assert!(has(&errors(&c), "sits in slot Weapon"));

    let mut c = base();
    c.equipment
        .get_mut(key.as_str())
        .unwrap()
        .ranged_attack_bonus = None;
    assert!(has(&errors(&c), "needs a Ranged offence bonus above 0"));

    let mut c = base();
    let magic = recipe_keys(&c, "magic_armour").remove(0);
    c.equipment
        .get_mut(magic.as_str())
        .unwrap()
        .magic_attack_bonus = Some(0);
    assert!(has(&errors(&c), "needs a Magic offence bonus above 0"));
}

#[test]
fn a_material_with_no_source_is_a_warning_not_an_error() {
    let mut c = base();
    let key = recipe_keys(&c, "ranged_armour").remove(0);
    let material = c.crafting_recipes[key.as_str()]
        .materials
        .keys()
        .next()
        .unwrap()
        .clone();
    // Remove every enemy and dungeon drop and gathering table that could source it, leaving the rest of the content intact.
    for e in c.enemies.values_mut() {
        e.drop_table.retain(|d| d.item != material);
        e.always_drops.retain(|d| d.item != material);
    }
    for d in c.dungeons.values_mut() {
        d.rare_drops.retain(|d| d.item != material);
    }
    for g in c.skills.values_mut().filter_map(|s| s.gathering.as_mut()) {
        for table in g.drop_tables.values_mut() {
            table.retain(|d| d.item != material);
        }
    }
    for npc in c.thieving_npcs.values_mut() {
        npc.loot_table.retain(|l| l.item != material);
    }
    let w = warnings(&c);
    assert!(
        has(
            &w,
            &format!("`{material}` has no drop, gathering, rune or recipe source")
        ),
        "{w:?}"
    );
    assert!(!has(&errors(&c), "has no drop, gathering"));
}
