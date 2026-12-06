//! Prestige point economy.
//!
//! Origin: Android `simulator/PrestigePoints.kt` and the cap clamp in `PlayerRepository.prestigeSkill`
//! (`PlayerRepository.kt:1388-1389`). Prestiging a maxed skill always awards exactly [`BASE_POINTS`];
//! XP banked past the cap earns nothing extra.

use super::xp::{Level, xp_for_level};

/// Points awarded for prestiging a skill at the level cap.
pub const BASE_POINTS: u32 = 3;

/// Points granted per legacy prestige level in Android's one-time v1.14.0 migration. Only the constant
/// lives here; the migration itself belongs to the save importer (roadmap phase 5).
pub const LEGACY_POINTS_PER_LEVEL: u32 = 3;

/// Points awarded for prestiging a skill that holds `xp` total XP (0 below the level cap).
pub fn points_for_xp(xp: u64) -> u32 {
    if xp < xp_for_level(Level::MAX) {
        0
    } else {
        BASE_POINTS
    }
}

/// The new lifetime points total after prestiging a skill holding `xp`, limited to `cap` when `cap > 0`
/// (a cap of 0 means the skill has no purchasable nodes and is not limited, as in Android).
pub fn award_points(earned: u32, xp: u64, cap: u32) -> u32 {
    let total = earned.saturating_add(points_for_xp(xp));
    if cap > 0 { total.min(cap) } else { total }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cap_xp() -> u64 {
        xp_for_level(Level::MAX)
    }

    #[test]
    fn below_the_cap_earns_nothing() {
        assert_eq!(points_for_xp(cap_xp() - 1), 0);
        assert_eq!(points_for_xp(0), 0);
    }

    #[test]
    fn the_cap_earns_exactly_base_points() {
        assert_eq!(points_for_xp(cap_xp()), 3);
    }

    #[test]
    fn banked_xp_past_the_cap_earns_no_extra_points() {
        assert_eq!(points_for_xp(cap_xp() + 10_000_000), 3);
        assert_eq!(points_for_xp(cap_xp() + 100_000_000), 3);
        assert_eq!(points_for_xp(u64::MAX / 2), 3);
    }

    #[test]
    fn award_points_adds_and_applies_the_cap() {
        assert_eq!(award_points(0, cap_xp(), 0), 3);
        assert_eq!(award_points(6, cap_xp(), 0), 9);
        assert_eq!(award_points(6, cap_xp(), 7), 7);
        assert_eq!(award_points(7, cap_xp(), 7), 7);
        assert_eq!(award_points(6, cap_xp() - 1, 7), 6);
        assert_eq!(award_points(u32::MAX, cap_xp(), 0), u32::MAX);
    }
}
