//! Phase 1 exit criterion: every case of the Android `XpTableTest`, `PrestigePointsTest`, `HeirloomStatsTest` and
//! `BonusAttributionTest`
//! (`inspiration/android` @ `acb5e303`), one Rust test per Kotlin test, same numbers. Real content stands in for the
//! Kotlin fixtures (`heirloom_blade`: 9/12 to 128/143; `heirloom_pickaxe`: 1.25 to 5.25).

use std::collections::BTreeMap;

use if_content::{Content, ItemId, ModifierKind, ModifierValue, SkillId};
use if_core::modifiers::heirloom::{
    self, HeirloomInputs, owned_heirloom_keys, resolve, resolve_all,
};
use if_core::modifiers::tool::{ToolQuery, tool_efficiency};
use if_core::modifiers::{ModifierContext, ModifierSource, attribute_coins, blessing_xp_percent};
use if_core::skills::prestige::points_for_xp;
use if_core::skills::xp::{
    Level, level_for_xp, next_level_threshold, progress_fraction, xp_for_level, xp_to_next_level,
};

fn xp(level: u32) -> u64 {
    xp_for_level(Level::new(level))
}

fn l99() -> u64 {
    xp(99)
}

// ---- XpTableTest ----

#[test]
fn xp_known_anchor_thresholds_match_the_classic_table() {
    assert_eq!(xp(1), 0);
    assert_eq!(xp(2), 83);
    assert_eq!(xp(50), 101_333);
    assert_eq!(xp(99), 13_034_431);
}

#[test]
fn xp_thresholds_strictly_increase_across_the_whole_range() {
    for level in 2..=99 {
        assert!(xp(level) > xp(level - 1), "level {level}");
    }
}

#[test]
fn xp_for_level_clamps_out_of_range_levels() {
    assert_eq!(xp(0), xp(1));
    assert_eq!(xp(200), xp(99));
}

#[test]
fn xp_level_for_xp_is_the_inverse_at_every_threshold() {
    for level in 1..=99 {
        assert_eq!(u32::from(level_for_xp(xp(level)).get()), level);
    }
}

#[test]
fn xp_level_for_xp_maps_boundary_values() {
    assert_eq!(level_for_xp(0).get(), 1);
    assert_eq!(level_for_xp(82).get(), 1);
    assert_eq!(level_for_xp(83).get(), 2);
    assert_eq!(level_for_xp(13_034_431).get(), 99);
    assert_eq!(level_for_xp(u64::MAX).get(), 99);
}

#[test]
fn xp_to_next_level_is_the_gap_and_zero_at_max() {
    assert_eq!(xp_to_next_level(0), 83);
    assert_eq!(xp_to_next_level(l99()), 0);
    assert_eq!(xp_to_next_level(u64::MAX), 0);
}

#[test]
fn xp_next_level_threshold_returns_the_upcoming_threshold() {
    assert_eq!(next_level_threshold(0), 83);
    assert_eq!(next_level_threshold(l99()), l99());
}

#[test]
fn xp_progress_fraction_stays_within_bounds_and_is_full_at_max() {
    assert!((progress_fraction(0) - 0.0).abs() < 0.0001);
    assert!((progress_fraction(l99()) - 1.0).abs() < 0.0001);
    assert!((progress_fraction(41) - 0.5).abs() < 0.05);
    for x in [0, 50, 1_000, 101_333, 5_000_000, 13_034_431] {
        assert!((0.0..=1.0).contains(&progress_fraction(x)), "{x}");
    }
}

// ---- PrestigePointsTest ----

#[test]
fn prestige_below_level_99_earns_nothing() {
    assert_eq!(points_for_xp(l99() - 1), 0);
    assert_eq!(points_for_xp(0), 0);
}

#[test]
fn prestige_level_99_earns_exactly_base_points() {
    assert_eq!(points_for_xp(l99()), 3);
}

#[test]
fn prestige_banked_xp_past_99_earns_no_extra_points() {
    assert_eq!(points_for_xp(l99() + 10_000_000), 3);
    assert_eq!(points_for_xp(l99() + 100_000_000), 3);
    assert_eq!(points_for_xp(u64::MAX / 4), 3);
}

// ---- HeirloomStatsTest ----

#[test]
fn heirloom_level_1_item_at_gate_level_equals_base_stats() {
    let c = Content::embedded().unwrap();
    let r = resolve(&c.equipment["heirloom_blade"], 0, 85);
    assert_eq!((r.attack_bonus, r.strength_bonus), (9, 12));
}

#[test]
fn heirloom_level_99_item_at_gate_level_equals_max_stats() {
    let c = Content::embedded().unwrap();
    let r = resolve(&c.equipment["heirloom_blade"], l99(), 85);
    assert_eq!((r.attack_bonus, r.strength_bonus), (128, 143));
}

#[test]
fn heirloom_prestige_nerf_collapses_a_maxed_item_toward_base() {
    let c = Content::embedded().unwrap();
    let r = resolve(&c.equipment["heirloom_blade"], l99(), 1);
    assert!((9..=12).contains(&r.attack_bonus), "{}", r.attack_bonus);
}

#[test]
fn heirloom_gate_is_flat_above_85() {
    let c = Content::embedded().unwrap();
    let b = &c.equipment["heirloom_blade"];
    let (a, z) = (resolve(b, l99(), 85), resolve(b, l99(), 99));
    assert_eq!(
        (a.attack_bonus, a.strength_bonus),
        (z.attack_bonus, z.strength_bonus)
    );
}

#[test]
fn heirloom_item_xp_is_capped_at_the_level_99_threshold() {
    let c = Content::embedded().unwrap();
    let b = &c.equipment["heirloom_blade"];
    assert_eq!(heirloom::level(u64::MAX).get(), 99);
    assert_eq!(
        resolve(b, u64::MAX, 85).attack_bonus,
        resolve(b, l99(), 85).attack_bonus
    );
}

#[test]
#[expect(
    clippy::cast_possible_truncation,
    reason = "modifier values are Float on Android"
)]
fn heirloom_tool_efficiency_lerps_between_base_and_max() {
    let c = Content::embedded().unwrap();
    let pickaxe = &c.equipment["heirloom_pickaxe"];
    let mining = |item_xp: u64| -> f32 {
        let resolved = resolve(pickaxe, item_xp, 85);
        let m = resolved
            .modifiers
            .iter()
            .find(|m| {
                m.kind == ModifierKind::ToolEfficiency
                    && m.skill.as_ref().map(SkillId::as_str) == Some("mining")
            })
            .expect("mining tool_efficiency entry");
        match m.value {
            ModifierValue::Fixed(v) => v as f32,
            ModifierValue::Scaled { .. } => panic!("unresolved"),
        }
    };
    assert!((mining(0) - 1.25).abs() < 0.001);
    assert!((mining(l99()) - 5.25).abs() < 0.001);
    let mid = mining(xp(50));
    assert!(mid > 1.25 && mid < 5.25, "{mid}");
    // the same number through the public tool-efficiency query
    let levels: BTreeMap<SkillId, u32> = [("mining".into(), 85)].into();
    let heirloom_xp: BTreeMap<ItemId, u64> = [("heirloom_pickaxe".into(), l99())].into();
    let efficiency = tool_efficiency(
        &c.equipment,
        &ToolQuery {
            item: Some("heirloom_pickaxe"),
            skill: "mining",
            resource_level_required: None,
            skill_levels: &levels,
            heirloom_xp: &heirloom_xp,
        },
    );
    assert!((efficiency - 5.25).abs() < 0.001, "{efficiency}");
}

#[test]
fn heirloom_non_heirloom_items_pass_through_resolve_untouched() {
    let c = Content::embedded().unwrap();
    let plain = &c.equipment["bronze_pickaxe"];
    assert_eq!(&*resolve(plain, 0, 1), plain);
}

#[test]
fn heirloom_resolve_all_only_replaces_heirloom_entries() {
    let c = Content::embedded().unwrap();
    let levels: BTreeMap<SkillId, u32> = [("attack".into(), 85)].into();
    let heirloom_xp: BTreeMap<ItemId, u64> = [("heirloom_blade".into(), l99())].into();
    let all = resolve_all(
        c.equipment.iter(),
        HeirloomInputs {
            levels: &levels,
            heirloom_xp: &heirloom_xp,
        },
    );
    assert!(
        all.iter()
            .all(|(k, _)| c.equipment[*k].heirloom_skill.is_some())
    );
    assert!(all.iter().all(|(k, _)| *k != "bronze_pickaxe"));
    let blade = all.iter().find(|(k, _)| *k == "heirloom_blade").unwrap();
    assert_eq!(blade.1.attack_bonus, 128);
}

#[test]
fn heirloom_owned_keys_picks_only_owned_heirlooms() {
    let c = Content::embedded().unwrap();
    let inv: BTreeMap<ItemId, u32> =
        [("heirloom_blade".into(), 1), ("bronze_pickaxe".into(), 3)].into();
    let owned = owned_heirloom_keys(c.equipment.iter(), &inv);
    assert_eq!(owned.into_iter().collect::<Vec<_>>(), ["heirloom_blade"]);
}

// `slotForSkill` has no counterpart by design: the SDK derives the credited item from content
// (`heirloom_for_skill`, covered in `heirloom_tool.rs`), see the heirloom-stats proposal.

// ---- BonusAttributionTest ----

/// Kotlin `splitCoinBonus(combined, blessingMult, petMult)`: (blessing portion, pet portion).
fn split_coin_bonus(combined: i64, blessing: f32, pet: f32) -> (i64, i64) {
    let a = attribute_coins(
        combined,
        &[
            (ModifierSource::Blessing, blessing),
            (ModifierSource::Pet, pet),
        ],
    );
    (a.portions[0].amount, a.portions[1].amount)
}

#[test]
fn bonus_pet_only_bonus_is_not_attributed_to_blessing() {
    // No blessing (1.0x) + Golden Goose pet (+10%): blessing portion 0, pet portion 100.
    assert_eq!(split_coin_bonus(1000, 1.0, 1.1), (0, 100));
}

#[test]
fn bonus_blessing_only_bonus_carries_no_pet_portion() {
    assert_eq!(split_coin_bonus(1000, 1.1, 1.0), (100, 0));
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "the legacy total mirrors Kotlin's `toDouble()` and `toLong()`"
)]
fn bonus_split_preserves_todays_displayed_total() {
    let cases: [(i64, f32, f32); 6] = [
        (1000, 1.0, 1.0),
        (1000, 1.0, 1.1),
        (1000, 1.5, 1.0),
        (1000, 1.5, 1.25),
        (999, 1.37, 1.1),
        (0, 1.5, 1.1),
    ];
    for (combined, blessing, pet) in cases {
        // Kotlin: (combined.toDouble() * (blessing * pet)).toLong(), the product formed in f32.
        let legacy_total = (combined as f64 * f64::from(blessing * pet)) as i64;
        let (b, p) = split_coin_bonus(combined, blessing, pet);
        assert_eq!(
            combined + b + p,
            legacy_total,
            "total {combined} {blessing} {pet}"
        );
    }
}

#[test]
fn bonus_isle_and_ironman_run_predictions_at_base_blessing_percent() {
    let normal = ModifierContext::default();
    let isle = ModifierContext {
        on_elder_isle: true,
        ..normal
    };
    let ironman = ModifierContext {
        ironman: true,
        ..normal
    };
    assert_eq!(blessing_xp_percent(&isle, 1.5), 0);
    assert_eq!(blessing_xp_percent(&ironman, 1.5), 0);
    assert_eq!(blessing_xp_percent(&normal, 1.5), 50);
    // Float 1.05f truncates to 4 without rounding; the display must read 5%.
    assert_eq!(blessing_xp_percent(&normal, 1.05), 5);
}
