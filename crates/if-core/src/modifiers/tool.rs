//! Tool efficiency: a better tool is worth more on a lower-tier resource (`ToolEfficiency.kt`).
//!
//! Scope-driven, not slot-driven: the rule reads an item's `tool_efficiency` modifiers scoped to the skill being
//! worked. A global `tool_efficiency` (a ring that speeds up everything) gets no tier bonus and stays in
//! [`gear_modifiers`](super::gear_modifiers). Elder Isle and ironman guards live in the modifier stack, not here.

use std::collections::BTreeMap;

use if_content::{
    Content, EquipmentData, ItemId, KeyMap, ModifierKind, ModifierOp, ModifierValue, SkillId,
};

use super::heirloom::{self, GATE_LEVEL};
use super::stack::{Modifier, ModifierScope, ModifierSource, Op, Origin, Provenance};

/// The skill levels at which a tool (or a resource) steps up a tier. The last equals [`GATE_LEVEL`] by design, not
/// by derivation.
pub const TOOL_TIERS: [u32; 6] = [1, 15, 30, 55, 70, 85];

/// What each tier above the resource's adds to the efficiency.
pub const TIER_BONUS_PER_STEP: f32 = 0.25;

/// The tier of a level: the last entry of [`TOOL_TIERS`] that is at most `level`, 0 below the first.
pub fn tier_index(level: u32) -> usize {
    TOOL_TIERS
        .partition_point(|&t| t <= level)
        .saturating_sub(1)
}

/// One question: how efficient is `item` for `skill`?
#[derive(Debug, Clone, Copy)]
pub struct ToolQuery<'a> {
    /// The equipped item to evaluate.
    pub item: Option<&'a str>,
    /// The skill being worked.
    pub skill: &'a str,
    /// The level the resource needs; `None` gives no tier bonus.
    pub resource_level_required: Option<u32>,
    /// Missing skill is level 1.
    pub skill_levels: &'a BTreeMap<SkillId, u32>,
    /// Missing item is 0.
    pub heirloom_xp: &'a BTreeMap<ItemId, u64>,
}

/// The tier-adjusted value of the item's `tool_efficiency` entries for `skill`, `None` if it has none.
#[expect(
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    reason = "tier indices are below TOOL_TIERS.len(), so the i64 difference and its f32 are exact"
)]
fn adjusted(
    key: &str,
    eq: &EquipmentData,
    skill: &str,
    resource: Option<u32>,
    levels: &BTreeMap<SkillId, u32>,
    heirloom_xp: &BTreeMap<ItemId, u64>,
) -> Option<f32> {
    let heirloom_skill = eq.heirloom_skill.as_ref();
    let resolved = match heirloom_skill {
        Some(hs) => {
            let xp = heirloom_xp.get(key).copied().unwrap_or(0);
            let lvl = levels.get(hs).copied().unwrap_or(1);
            heirloom::resolve(eq, xp, lvl)
        }
        None => std::borrow::Cow::Borrowed(eq),
    };
    let mut entries = resolved.modifiers.iter().filter(|m| {
        m.kind == ModifierKind::ToolEfficiency
            && m.skill.as_ref().map(SkillId::as_str) == Some(skill)
            && m.effective_op() == Some(ModifierOp::Mul)
    });
    let first = entries.next()?;
    let base = entries.fold(value_f32(first.value), |acc, m| acc * value_f32(m.value));
    let Some(resource) = resource else {
        return Some(base);
    };
    let tool_level = match heirloom_skill {
        // An heirloom acts as the tier its wielder can wield.
        Some(hs) => levels.get(hs).copied().unwrap_or(1).min(GATE_LEVEL),
        None => eq.requirements.get(skill).copied().unwrap_or(1),
    };
    let diff = tier_index(tool_level) as i64 - tier_index(resource) as i64;
    Some(if diff > 0 {
        base * (1.0 + TIER_BONUS_PER_STEP * diff as f32)
    } else {
        base
    })
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "Kotlin parity: modifier values are Float on Android"
)]
fn value_f32(v: ModifierValue) -> f32 {
    match v {
        ModifierValue::Fixed(v) | ModifierValue::Scaled { base: v, .. } => v as f32,
    }
}

/// The efficiency of one item for the skill, 1.0 for no item, an unknown item or an item without a tool entry for
/// the skill. A tool below the resource's tier is not penalised.
pub fn tool_efficiency(equipment: &KeyMap<ItemId, EquipmentData>, q: &ToolQuery<'_>) -> f32 {
    q.item
        .and_then(|key| Some((key, equipment.get(key)?)))
        .and_then(|(key, eq)| {
            adjusted(
                key,
                eq,
                q.skill,
                q.resource_level_required,
                q.skill_levels,
                q.heirloom_xp,
            )
        })
        .unwrap_or(1.0)
}

/// The planner's tool terms for working `skill`: for every equipped item with a `tool_efficiency` entry scoped to
/// the skill, one tier-adjusted `Gear` `Mul` term. Pair it with `gear_modifiers(equipped, Some(skill))`, which
/// leaves exactly those entries out, so nothing is counted twice.
pub fn tool_modifiers(
    equipment: &KeyMap<ItemId, EquipmentData>,
    equipped: &[&str],
    skill: &str,
    resource_level_required: Option<u32>,
    skill_levels: &BTreeMap<SkillId, u32>,
    heirloom_xp: &BTreeMap<ItemId, u64>,
) -> Vec<Modifier> {
    equipped
        .iter()
        .filter_map(|&key| {
            let eq = equipment.get(key)?;
            let v = adjusted(
                key,
                eq,
                skill,
                resource_level_required,
                skill_levels,
                heirloom_xp,
            )?;
            Some(Modifier {
                kind: ModifierKind::ToolEfficiency,
                source: ModifierSource::Gear,
                scope: ModifierScope::Skill(SkillId::from(skill)),
                op: Op::Mul(f64::from(v)),
                origin: Origin::Earned,
                on_elder_isle: true,
                provenance: Provenance::Item(ItemId::from(key)),
            })
        })
        .collect()
}

/// The speed-up of a crafting session. Only smithing (recipe), cooking (recipe) and firemaking (log) have one; the
/// product of the equipped tools' tier-adjusted efficiencies for the skill, 1.0 for an unknown recipe or another
/// skill.
pub fn craft_duration_efficiency(
    content: &Content,
    skill: &str,
    activity_key: &str,
    equipped: &[&str],
    skill_levels: &BTreeMap<SkillId, u32>,
    heirloom_xp: &BTreeMap<ItemId, u64>,
) -> f32 {
    let level = match skill {
        "smithing" => content
            .smithing_recipes
            .get(activity_key)
            .map(|r| r.level_required),
        "cooking" => content
            .cooking_recipes
            .get(activity_key)
            .map(|r| r.level_required),
        "firemaking" => content.logs.get(activity_key).map(|l| l.level_required),
        _ => None,
    };
    let Some(level) = level else { return 1.0 };
    equipped
        .iter()
        .map(|&item| {
            let q = ToolQuery {
                item: Some(item),
                skill,
                resource_level_required: Some(level),
                skill_levels,
                heirloom_xp,
            };
            tool_efficiency(&content.equipment, &q)
        })
        .product()
}
