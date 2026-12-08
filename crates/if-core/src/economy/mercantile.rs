//! The Mercantile trading ladder.
//!
//! Origin: Android `simulator/MercantilePerks.kt`. The shop buy discount and sell bonus climb together,
//! 5% per tier, so the shop's real prices and the perks summary can never drift apart.

use crate::skills::MAX_LEVEL;

/// Levels at which the trade percentage improves; the last tier is the level cap.
pub const TIER_LEVELS: [u32; 5] = [20, 40, 60, 80, MAX_LEVEL as u32];

/// Percentage points gained per tier.
pub const PCT_PER_TIER: u32 = 5;

/// Percent (0..=25) that shop buy prices drop and sell prices rise at `level`.
#[expect(
    clippy::cast_possible_truncation,
    reason = "counts at most TIER_LEVELS.len() = 5 tiers"
)]
pub fn trade_pct(level: u32) -> u32 {
    TIER_LEVELS.iter().filter(|&&tier| level >= tier).count() as u32 * PCT_PER_TIER
}

/// The next level that improves the trade percentages, or `None` once maxed.
pub fn next_tier_level(level: u32) -> Option<u32> {
    TIER_LEVELS.iter().copied().find(|&tier| level < tier)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trade_pct_climbs_five_points_per_tier() {
        assert_eq!(trade_pct(1), 0);
        assert_eq!(trade_pct(19), 0);
        assert_eq!(trade_pct(20), 5);
        assert_eq!(trade_pct(39), 5);
        assert_eq!(trade_pct(40), 10);
        assert_eq!(trade_pct(60), 15);
        assert_eq!(trade_pct(80), 20);
        assert_eq!(trade_pct(98), 20);
        assert_eq!(trade_pct(99), 25);
        assert_eq!(trade_pct(500), 25);
    }

    #[test]
    fn next_tier_level_is_the_first_unreached_tier() {
        assert_eq!(next_tier_level(1), Some(20));
        assert_eq!(next_tier_level(20), Some(40));
        assert_eq!(next_tier_level(80), Some(99));
        assert_eq!(next_tier_level(99), None);
    }

    #[test]
    fn the_last_tier_is_the_level_cap() {
        assert_eq!(TIER_LEVELS[TIER_LEVELS.len() - 1], u32::from(MAX_LEVEL));
    }
}
