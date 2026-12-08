//! The XP curve and level maths.
//!
//! Origin: Android `simulator/XpTable.kt`. The curve is
//! `XP(n) = floor(1/4 * sum_{k=1}^{n-1} floor(k + 300 * 2^(k/7)))`. The values are a committed
//! literal (see `xp_table.rs`) so every platform gets identical integers and nothing is computed at
//! start-up; a test regenerates them from the formula and compares them with the Android fixture.

use super::xp_table::XP_TABLE;

/// The highest level of every skill. The only place the cap is written; everything else derives from it.
pub const MAX_LEVEL: u8 = 99;

/// Number of table entries (levels `1..=MAX_LEVEL`).
pub const TABLE_LEN: usize = MAX_LEVEL as usize;

/// A skill level, always within `1..=MAX_LEVEL`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Level(u8);

impl Level {
    pub const MIN: Level = Level(1);
    pub const MAX: Level = Level(MAX_LEVEL);

    /// Clamps any value into `1..=MAX_LEVEL`, like Android's `coerceIn(1, 99)`.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "clamped to 1..=MAX_LEVEL, which fits in u8"
    )]
    pub fn new(level: u32) -> Level {
        Level(level.clamp(1, u32::from(MAX_LEVEL)) as u8)
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

impl From<Level> for u32 {
    fn from(level: Level) -> u32 {
        u32::from(level.0)
    }
}

/// The whole table: entry `n - 1` is the total XP needed to be at level `n`.
pub fn xp_table() -> &'static [u64; TABLE_LEN] {
    &XP_TABLE
}

/// Total XP needed to be at `level`.
pub fn xp_for_level(level: Level) -> u64 {
    XP_TABLE[level.0 as usize - 1]
}

/// The level reached with `xp` total XP; XP past the cap stays banked at [`MAX_LEVEL`].
#[expect(
    clippy::cast_possible_truncation,
    reason = "a partition point of the table is at most TABLE_LEN = MAX_LEVEL, which fits in u8"
)]
pub fn level_for_xp(xp: u64) -> Level {
    let reached = XP_TABLE.partition_point(|&threshold| threshold <= xp);
    Level(reached.max(1) as u8)
}

/// XP still needed for the next level; 0 at the cap.
pub fn xp_to_next_level(xp: u64) -> u64 {
    let level = level_for_xp(xp);
    if level == Level::MAX {
        0
    } else {
        XP_TABLE[level.0 as usize] - xp
    }
}

/// XP at which the next level begins; the cap's own threshold at the cap.
pub fn next_level_threshold(xp: u64) -> u64 {
    let level = level_for_xp(xp);
    if level == Level::MAX {
        xp_for_level(Level::MAX)
    } else {
        XP_TABLE[level.0 as usize]
    }
}

/// Progress through the current level as a fraction in `0.0..=1.0`; 1.0 at the cap.
#[expect(
    clippy::cast_precision_loss,
    reason = "Kotlin parity: Android divides `toFloat()` values; f32 precision is all a progress bar needs"
)]
pub fn progress_fraction(xp: u64) -> f32 {
    let level = level_for_xp(xp);
    if level == Level::MAX {
        return 1.0;
    }
    let start = xp_for_level(level);
    let end = XP_TABLE[level.0 as usize];
    ((xp - start) as f32 / (end - start) as f32).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lvl(n: u32) -> Level {
        Level::new(n)
    }

    #[test]
    fn known_anchor_thresholds_match_the_classic_table() {
        assert_eq!(xp_for_level(lvl(1)), 0);
        assert_eq!(xp_for_level(lvl(2)), 83);
        assert_eq!(xp_for_level(lvl(50)), 101_333);
        assert_eq!(xp_for_level(lvl(99)), 13_034_431);
    }

    #[test]
    fn thresholds_strictly_increase_across_the_whole_range() {
        for n in 2..=u32::from(MAX_LEVEL) {
            assert!(xp_for_level(lvl(n)) > xp_for_level(lvl(n - 1)), "level {n}");
        }
    }

    #[test]
    fn level_clamps_out_of_range_values() {
        assert_eq!(lvl(0), Level::MIN);
        assert_eq!(lvl(200), Level::MAX);
        assert_eq!(xp_for_level(lvl(0)), xp_for_level(lvl(1)));
        assert_eq!(xp_for_level(lvl(200)), xp_for_level(lvl(99)));
    }

    #[test]
    fn level_for_xp_is_the_inverse_of_xp_for_level_at_every_threshold() {
        for n in 1..=u32::from(MAX_LEVEL) {
            assert_eq!(level_for_xp(xp_for_level(lvl(n))), lvl(n));
        }
    }

    #[test]
    fn level_for_xp_maps_boundary_values() {
        assert_eq!(level_for_xp(0), lvl(1));
        assert_eq!(level_for_xp(82), lvl(1));
        assert_eq!(level_for_xp(83), lvl(2));
        assert_eq!(level_for_xp(13_034_431), lvl(99));
        assert_eq!(level_for_xp(u64::MAX), lvl(99));
    }

    #[test]
    fn xp_to_next_level_is_the_gap_and_zero_at_the_cap() {
        assert_eq!(xp_to_next_level(0), 83);
        assert_eq!(xp_to_next_level(xp_for_level(lvl(99))), 0);
        assert_eq!(xp_to_next_level(u64::MAX), 0);
    }

    #[test]
    fn next_level_threshold_returns_the_upcoming_threshold() {
        assert_eq!(next_level_threshold(0), 83);
        assert_eq!(
            next_level_threshold(xp_for_level(lvl(99))),
            xp_for_level(lvl(99))
        );
    }

    #[test]
    fn progress_fraction_stays_within_bounds_and_is_full_at_the_cap() {
        assert!((progress_fraction(0) - 0.0).abs() < 1e-4);
        assert!((progress_fraction(xp_for_level(lvl(99))) - 1.0).abs() < 1e-4);
        assert!((progress_fraction(41) - 0.5).abs() < 0.05);
        for xp in [0, 50, 1_000, 101_333, 5_000_000, 13_034_431] {
            assert!((0.0..=1.0).contains(&progress_fraction(xp)), "xp {xp}");
        }
    }

    /// The literal must equal the Android formula (same f64 operations, same order).
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Kotlin parity: the Android formula uses the same f64 casts; k < 99 and the sum is positive"
    )]
    fn table_from_formula() -> [u64; TABLE_LEN] {
        let mut table = [0u64; TABLE_LEN];
        let mut accumulator = 0.0_f64;
        for (k, entry) in table.iter_mut().enumerate().skip(1) {
            accumulator += (k as f64 + 300.0 * 2.0_f64.powf(k as f64 / 7.0)).floor();
            *entry = (accumulator / 4.0) as u64;
        }
        table
    }

    #[test]
    fn literal_table_matches_the_android_formula() {
        assert_eq!(&table_from_formula(), xp_table());
    }

    #[test]
    fn literal_table_matches_the_android_fixture() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../../../../fixtures/android/xp_table.json"))
                .unwrap();
        let levels = fixture["levels"].as_object().unwrap();
        assert_eq!(levels.len(), TABLE_LEN);
        for n in 1..=u32::from(MAX_LEVEL) {
            let expected = levels[&n.to_string()].as_u64().unwrap();
            assert_eq!(xp_for_level(lvl(n)), expected, "level {n}");
        }
    }

    /// Regenerates `xp_table.rs`: `cargo test -p if-core -- --ignored print_xp_table --nocapture`.
    #[test]
    #[ignore = "generator: prints the literal table"]
    fn print_xp_table() {
        let table = table_from_formula();
        for row in table.chunks(6) {
            let cells: Vec<String> = row.iter().map(u64::to_string).collect();
            println!("    {},", cells.join(", "));
        }
    }
}
