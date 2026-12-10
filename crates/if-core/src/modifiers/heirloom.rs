//! Heirloom items: an item levels on its own XP and is weakened while its wielder's skill is below the gate.
//!
//! The arithmetic is Kotlin's, step for step, in `f32` (`HeirloomStats.kt:27-82`), so saved Android items resolve
//! to the same numbers.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use if_content::{CombatStyle, EquipSlot, EquipmentData, ItemId, ModifierValue, SkillId};

use crate::skills::xp::{Level, MAX_LEVEL, level_for_xp, xp_for_level};

/// Below this skill level the item is scaled down proportionally.
pub const GATE_LEVEL: u32 = 85;

/// The XP at which the item reaches its maximum level; more XP changes nothing.
pub fn xp_cap() -> u64 {
    xp_for_level(Level::MAX)
}

/// The item level for `item_xp` (1 to [`MAX_LEVEL`]).
pub fn level(item_xp: u64) -> Level {
    level_for_xp(item_xp.min(xp_cap()))
}

/// `((level - 1) / (MAX_LEVEL - 1)) * (clamp(skill_level, 1, GATE_LEVEL) / GATE_LEVEL)`, in `f32`, in that order.
#[expect(
    clippy::cast_precision_loss,
    reason = "Kotlin parity: `toFloat()`; both values are at most GATE_LEVEL, so the casts are exact"
)]
pub fn scale_fraction(item_xp: u64, skill_level: u32) -> f32 {
    let item_fraction = f32::from(level(item_xp).get() - 1) / f32::from(MAX_LEVEL - 1);
    let gate_fraction = skill_level.clamp(1, GATE_LEVEL) as f32 / GATE_LEVEL as f32;
    item_fraction * gate_fraction
}

/// `base + (max - base) * f`, rounded (`roundToInt()` differs only on negative ties).
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "Kotlin parity: the stat is lerped in Float and rounded back with `roundToInt()`"
)]
fn lerp_stat(base: i32, max: i32, f: f32) -> i32 {
    (base as f32 + (max - base) as f32 * f).round() as i32
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "Kotlin parity: modifier values are lerped in Float"
)]
fn lerp_value(base: f64, max: f64, f: f32) -> f64 {
    let (b, m) = (base as f32, max as f32);
    f64::from(b + (m - b) * f)
}

/// The effective item for `item_xp` and the wielder's `skill_level` in the item's own skill. A non-heirloom is
/// returned as it is, without a copy.
///
/// One factor `f` scales everything: the stat fields run from `heirloom_base` (item level 1) to the plain field
/// (item level 99), the optional stats only when the entry has them, and every `base`/`max` modifier becomes a plain
/// value.
pub fn resolve(eq: &EquipmentData, item_xp: u64, skill_level: u32) -> Cow<'_, EquipmentData> {
    if eq.heirloom_skill.is_none() {
        return Cow::Borrowed(eq);
    }
    let base = eq.heirloom_base.clone().unwrap_or_default();
    let f = scale_fraction(item_xp, skill_level);
    let mut out = eq.clone();
    out.attack_bonus = lerp_stat(base.attack_bonus, eq.attack_bonus, f);
    out.strength_bonus = lerp_stat(base.strength_bonus, eq.strength_bonus, f);
    out.defense_bonus = lerp_stat(base.defense_bonus, eq.defense_bonus, f);
    out.ranged_attack_bonus = eq
        .ranged_attack_bonus
        .map(|m| lerp_stat(base.ranged_attack_bonus, m, f));
    out.ranged_strength_bonus = eq
        .ranged_strength_bonus
        .map(|m| lerp_stat(base.ranged_strength_bonus, m, f));
    out.magic_attack_bonus = eq
        .magic_attack_bonus
        .map(|m| lerp_stat(base.magic_attack_bonus, m, f));
    out.magic_damage_bonus = eq
        .magic_damage_bonus
        .map(|m| lerp_stat(base.magic_damage_bonus, m, f));
    for m in &mut out.modifiers {
        if let ModifierValue::Scaled { base, max } = m.value {
            m.value = ModifierValue::Fixed(lerp_value(base, max, f));
        }
    }
    Cow::Owned(out)
}

/// What [`resolve_all`] reads from the player.
#[derive(Debug, Clone, Copy)]
pub struct HeirloomInputs<'a> {
    /// The wielder's skill levels; a missing skill is level 1.
    pub levels: &'a BTreeMap<SkillId, u32>,
    /// Item XP by item key; a missing item has 0.
    pub heirloom_xp: &'a BTreeMap<ItemId, u64>,
}

/// Every heirloom of the content, resolved. Only these entries are returned, not a copy of the whole table.
pub fn resolve_all<'c>(
    equipment: impl IntoIterator<Item = (&'c ItemId, &'c EquipmentData)>,
    inputs: HeirloomInputs<'_>,
) -> Vec<(&'c str, EquipmentData)> {
    equipment
        .into_iter()
        .filter_map(|(key, eq)| {
            let skill = eq.heirloom_skill.as_ref()?;
            let xp = inputs.heirloom_xp.get(key).copied().unwrap_or(0);
            let lvl = inputs.levels.get(skill).copied().unwrap_or(1);
            Some((key.as_str(), resolve(eq, xp, lvl).into_owned()))
        })
        .collect()
}

/// The heirlooms among the inventory keys (a boss must not roll one the player already owns).
pub fn owned_heirloom_keys<'c, V>(
    equipment: impl IntoIterator<Item = (&'c ItemId, &'c EquipmentData)>,
    inventory: &BTreeMap<ItemId, V>,
) -> BTreeSet<&'c str> {
    equipment
        .into_iter()
        .filter(|(key, eq)| eq.heirloom_skill.is_some() && inventory.contains_key(*key))
        .map(|(key, _)| key.as_str())
        .collect()
}

/// The equipped heirloom that earns XP of `skill`: the one whose `heirloom_skill` is `skill`; a weapon must also
/// carry the fighting `style` (`None` credits no weapon). Two such items (only through mods) resolve to the lower
/// key.
pub fn heirloom_for_skill<'c, K: AsRef<str> + 'c>(
    equipped: impl IntoIterator<Item = (&'c K, &'c EquipmentData)>,
    skill: &str,
    style: Option<CombatStyle>,
) -> Option<&'c str> {
    equipped
        .into_iter()
        .filter(|(_, eq)| eq.heirloom_skill.as_ref().map(SkillId::as_str) == Some(skill))
        .filter(|(_, eq)| {
            eq.slot != EquipSlot::Weapon || style.is_some_and(|s| eq.combat_style == Some(s))
        })
        .map(|(key, _)| key.as_ref())
        .min()
}
