//! How the terms of each [`ModifierKind`] start and what bounds the result.

use if_content::ModifierKind;

/// The unit of `add` terms as authored in content. `mul` terms are always plain factors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueUnit {
    /// Percentage points: `5` means `+0.05` in the stack.
    Percent,
    /// Added as they are (a flat stat, or a bonus on a factor).
    Flat,
}

/// One row per kind, fixed in code.
///
/// Bounds follow Android where it has one (death keep at most 0.60, input save at most 0.5, blessing cost and buy
/// price at least 0.5, speed kinds at least 0.1 so a duration can never be infinite). The floors of 0 on the other
/// kinds are ours: they only matter when penalties push a result below zero. `BonusRoll` and `BlessingDuration`
/// are provisional until the prestige and blessing sources are wired.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KindSpec {
    /// The starting value of a resolve (1.0 for multipliers).
    pub base: f64,
    pub unit: ValueUnit,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

const fn spec(base: f64, unit: ValueUnit, min: Option<f64>, max: Option<f64>) -> KindSpec {
    KindSpec {
        base,
        unit,
        min,
        max,
    }
}

#[expect(
    clippy::match_same_arms,
    reason = "one row per group of kinds reads as a table; equal rows are a coincidence of the values"
)]
pub const fn kind_spec(kind: ModifierKind) -> KindSpec {
    use ValueUnit::{Flat, Percent};
    match kind {
        ModifierKind::Xp | ModifierKind::Yield => spec(1.0, Percent, Some(0.0), None),
        ModifierKind::Coins => spec(1.0, Percent, Some(0.0), None),
        ModifierKind::ToolEfficiency | ModifierKind::SessionDuration => {
            spec(1.0, Flat, Some(0.1), None)
        }
        ModifierKind::BonusRoll => spec(0.0, Percent, Some(0.0), None),
        ModifierKind::DeathKeep => spec(0.10, Percent, Some(0.0), Some(0.60)),
        ModifierKind::InputSave => spec(0.0, Percent, Some(0.0), Some(0.5)),
        ModifierKind::BuyPrice => spec(1.0, Percent, Some(0.5), None),
        ModifierKind::SellPrice => spec(1.0, Percent, Some(0.0), None),
        ModifierKind::BlessingCost => spec(1.0, Percent, Some(0.5), None),
        ModifierKind::BlessingDuration => spec(1.0, Percent, Some(0.0), None),
        ModifierKind::WorkerXp => spec(1.0, Flat, Some(0.0), None),
        ModifierKind::DamageDealt | ModifierKind::DamageTaken => {
            spec(1.0, Percent, Some(0.0), None)
        }
        ModifierKind::CombatStat | ModifierKind::Luck => spec(0.0, Flat, None, None),
        ModifierKind::AntiLuck => spec(0.0, Flat, Some(0.0), None),
        ModifierKind::Entropy => spec(0.0, Flat, Some(0.0), Some(1.0)),
        ModifierKind::ChaosIntervention => spec(1.0, Percent, Some(0.0), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_a_sane_spec() {
        for kind in ModifierKind::ALL {
            let s = kind_spec(kind);
            assert!(s.base.is_finite(), "{kind:?}");
            if let (Some(min), Some(max)) = (s.min, s.max) {
                assert!(min < max, "{kind:?}");
            }
            if let Some(min) = s.min {
                assert!(s.base >= min, "{kind:?}: base below its own floor");
            }
            if let Some(max) = s.max {
                assert!(s.base <= max, "{kind:?}: base above its own cap");
            }
        }
    }

    #[test]
    fn android_bounds_are_kept() {
        assert_eq!(kind_spec(ModifierKind::DeathKeep).max, Some(0.60));
        assert_eq!(kind_spec(ModifierKind::InputSave).max, Some(0.5));
        assert_eq!(kind_spec(ModifierKind::BlessingCost).min, Some(0.5));
        assert_eq!(kind_spec(ModifierKind::BuyPrice).min, Some(0.5));
        assert_eq!(kind_spec(ModifierKind::ToolEfficiency).min, Some(0.1));
        assert_eq!(kind_spec(ModifierKind::DeathKeep).base, 0.10);
    }
}
