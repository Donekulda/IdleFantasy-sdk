//! Content vocabulary of gear boosts (ADR 0003): what a modifier changes, how it combines and the entry
//! that equipment carries in `EquipmentData::modifiers`. The composition rules live in `if-core`.

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use super::SkillId;

/// What a modifier changes. The set is **closed**; an unknown kind in content is a load error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModifierKind {
    Xp,
    Yield,
    Coins,
    ToolEfficiency,
    SessionDuration,
    BonusRoll,
    DeathKeep,
    InputSave,
    BuyPrice,
    SellPrice,
    BlessingCost,
    BlessingDuration,
    WorkerXp,
    /// Combat kinds: accepted by content now, read by the simulators from Phase 2.
    DamageDealt,
    DamageTaken,
    /// Targets one stat through [`GearModifier::stat`].
    CombatStat,
    /// Reserved (`core/luck`): signed; no rule reads it yet.
    Luck,
    /// Reserved (`core/luck`): damps luck; no rule reads it yet.
    AntiLuck,
    /// Pulls chances toward even odds, as a share from 0 to 1 (`core/entropy`).
    Entropy,
    /// Scales how often chaos intervention happens.
    ChaosIntervention,
}

impl ModifierKind {
    pub const ALL: [ModifierKind; 20] = [
        Self::Xp,
        Self::Yield,
        Self::Coins,
        Self::ToolEfficiency,
        Self::SessionDuration,
        Self::BonusRoll,
        Self::DeathKeep,
        Self::InputSave,
        Self::BuyPrice,
        Self::SellPrice,
        Self::BlessingCost,
        Self::BlessingDuration,
        Self::WorkerXp,
        Self::DamageDealt,
        Self::DamageTaken,
        Self::CombatStat,
        Self::Luck,
        Self::AntiLuck,
        Self::Entropy,
        Self::ChaosIntervention,
    ];

    /// The `op` an entry may omit: tool efficiency multiplies; xp, yield and coins add percentage points.
    /// Every other kind must state its `op`.
    pub const fn default_op(self) -> Option<ModifierOp> {
        match self {
            Self::ToolEfficiency => Some(ModifierOp::Mul),
            Self::Xp | Self::Yield | Self::Coins => Some(ModifierOp::Add),
            _ => None,
        }
    }

    /// What content may author for `op`, in the content unit (percentage points or flat for `add`, a factor
    /// for `mul`). Deliberately generous: negatives are legal (penalties); the range only catches typos.
    /// The effective floors and caps of a kind are applied by the modifier stack, not here.
    pub fn value_range(self, op: ModifierOp) -> RangeInclusive<f64> {
        match op {
            ModifierOp::Add => -1000.0..=1000.0,
            ModifierOp::Mul => 0.001..=100.0,
        }
    }
}

/// The stat fields of `EquipmentData` that a `combat_stat` modifier can target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CombatStat {
    AttackBonus,
    StrengthBonus,
    DefenseBonus,
    RangedAttackBonus,
    RangedStrengthBonus,
    MagicAttackBonus,
    MagicDamageBonus,
}

/// How a term combines: `add` terms are summed, `mul` terms multiplied in sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModifierOp {
    Add,
    Mul,
}

/// The value of a gear boost: fixed, or for heirlooms a pair that is blended by item level (`base` at item
/// level 1, `max` at the maximum level).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ModifierValue {
    Fixed(f64),
    Scaled { base: f64, max: f64 },
}

/// One boost entry of `EquipmentData::modifiers`. Any [`ModifierKind`] may be boosted by any equipment.
/// `skill: None` is global; `Some` scopes the boost to one skill (not allowed for `combat_stat`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawGearModifier", into = "RawGearModifier")]
pub struct GearModifier {
    pub kind: ModifierKind,
    pub skill: Option<SkillId>,
    /// Required for `combat_stat`, forbidden for every other kind (checked by the validator).
    pub stat: Option<CombatStat>,
    /// Omitted only where the kind has a default ([`ModifierKind::default_op`]).
    pub op: Option<ModifierOp>,
    pub value: ModifierValue,
}

impl GearModifier {
    /// The op in force: the stated one, else the kind's default.
    pub fn effective_op(&self) -> Option<ModifierOp> {
        self.op.or(self.kind.default_op())
    }
}

/// The JSON shape: `value`, or `base` and `max` together.
#[derive(Serialize, Deserialize)]
struct RawGearModifier {
    kind: ModifierKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    skill: Option<SkillId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stat: Option<CombatStat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    op: Option<ModifierOp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    value: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    base: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    max: Option<f64>,
}

impl TryFrom<RawGearModifier> for GearModifier {
    type Error = String;

    fn try_from(raw: RawGearModifier) -> Result<Self, String> {
        let value = match (raw.value, raw.base, raw.max) {
            (Some(value), None, None) => ModifierValue::Fixed(value),
            (None, Some(base), Some(max)) => ModifierValue::Scaled { base, max },
            (None, None, None) => {
                return Err("a modifier needs `value`, or `base` and `max`".to_owned());
            }
            (Some(_), _, _) => {
                return Err("`value` cannot be combined with `base` or `max`".to_owned());
            }
            _ => return Err("`base` and `max` must be given together".to_owned()),
        };
        Ok(GearModifier {
            kind: raw.kind,
            skill: raw.skill,
            stat: raw.stat,
            op: raw.op,
            value,
        })
    }
}

impl From<GearModifier> for RawGearModifier {
    fn from(m: GearModifier) -> Self {
        let (value, base, max) = match m.value {
            ModifierValue::Fixed(v) => (Some(v), None, None),
            ModifierValue::Scaled { base, max } => (None, Some(base), Some(max)),
        };
        RawGearModifier {
            kind: m.kind,
            skill: m.skill,
            stat: m.stat,
            op: m.op,
            value,
            base,
            max,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each kind's place in [`ModifierKind::ALL`]. The match is exhaustive: a new kind does not compile until it is
    /// given the next number here and appended to `ALL` in the same place.
    fn position(kind: ModifierKind) -> usize {
        match kind {
            ModifierKind::Xp => 0,
            ModifierKind::Yield => 1,
            ModifierKind::Coins => 2,
            ModifierKind::ToolEfficiency => 3,
            ModifierKind::SessionDuration => 4,
            ModifierKind::BonusRoll => 5,
            ModifierKind::DeathKeep => 6,
            ModifierKind::InputSave => 7,
            ModifierKind::BuyPrice => 8,
            ModifierKind::SellPrice => 9,
            ModifierKind::BlessingCost => 10,
            ModifierKind::BlessingDuration => 11,
            ModifierKind::WorkerXp => 12,
            ModifierKind::DamageDealt => 13,
            ModifierKind::DamageTaken => 14,
            ModifierKind::CombatStat => 15,
            ModifierKind::Luck => 16,
            ModifierKind::AntiLuck => 17,
            ModifierKind::Entropy => 18,
            ModifierKind::ChaosIntervention => 19,
        }
    }

    #[test]
    fn all_lists_every_kind_once() {
        let positions: Vec<usize> = ModifierKind::ALL.iter().map(|k| position(*k)).collect();
        let expected: Vec<usize> = (0..ModifierKind::ALL.len()).collect();
        assert_eq!(positions, expected);
    }
}
