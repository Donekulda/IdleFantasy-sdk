//! The Infinite Tower (`TowerScaling.kt`): which enemies fight on a floor and how much tougher they get high up.
//!
//! The tiers and scaling parameters are content (`tower.json`). `f32` throughout, in Kotlin's operation order, so
//! results match Android bit for bit.

use std::borrow::Cow;

use if_content::{EnemyData, EnemySpawn, TowerData};

/// One floor, resolved against the tower content.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TowerFloor<'c> {
    /// The floor asked for, at least 1.
    pub floor: u32,
    pub spawns: &'c [EnemySpawn],
    pub recommended_level: u32,
    pub encounter_rate: f64,
    pub hp_mult: f32,
    pub stat_mult: f32,
}

/// 0 up to `start_floor`, then `(clamp(floor, start + 1, end) - start) / (end - start)`.
#[expect(
    clippy::cast_precision_loss,
    reason = "Kotlin parity: floor counts are converted with `toFloat()`"
)]
pub fn scaling_progress(tower: &TowerData, floor: u32) -> f32 {
    let s = &tower.scaling;
    if floor <= s.start_floor {
        return 0.0;
    }
    let at = floor.clamp(s.start_floor + 1, s.end_floor.max(s.start_floor + 1));
    (at - s.start_floor) as f32 / (s.end_floor.saturating_sub(s.start_floor)).max(1) as f32
}

/// `1 + progress * hp_extra`.
pub fn hp_scaling_mult(tower: &TowerData, floor: u32) -> f32 {
    1.0 + scaling_progress(tower, floor) * tower.scaling.hp_extra
}

/// `1 + progress * stat_extra`.
pub fn stat_scaling_mult(tower: &TowerData, floor: u32) -> f32 {
    1.0 + scaling_progress(tower, floor) * tower.scaling.stat_extra
}

/// The spawns of a floor: the last tier that starts at or below it (the first tier if none does).
fn spawns_of(tower: &TowerData, floor: u32) -> &[EnemySpawn] {
    let at = tower
        .tiers
        .partition_point(|t| t.from_floor <= floor)
        .saturating_sub(1);
    tower.tiers.get(at).map_or(&[], |t| &t.enemy_spawns)
}

/// Everything about a floor. Floor 0 ("not started") counts as floor 1.
pub fn floor_plan(tower: &TowerData, floor: u32) -> TowerFloor<'_> {
    let floor = floor.max(1);
    let rule = tower.recommended_level;
    TowerFloor {
        floor,
        spawns: spawns_of(tower, floor),
        recommended_level: floor.saturating_mul(rule.per_floor).min(rule.cap),
        encounter_rate: tower.encounter_rate,
        hp_mult: hp_scaling_mult(tower, floor),
        stat_mult: stat_scaling_mult(tower, floor),
    }
}

/// One enemy of the floor, scaled. Hit points (at least 1) and the attack and strength bonuses and the four
/// defences truncate toward zero; levels are untouched. Below the scaling start the enemy is returned as it is.
/// The caller scales only the spawns of the plan, one at a time.
#[expect(
    clippy::float_cmp,
    reason = "exactly 1.0 means no scaling; the multipliers are computed as `1.0 + 0.0 * extra` there"
)]
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Kotlin parity: stats are scaled in Float and truncated back with `toInt()`"
)]
pub fn scale_enemy<'e>(plan: &TowerFloor<'_>, enemy: &'e EnemyData) -> Cow<'e, EnemyData> {
    if plan.hp_mult == 1.0 && plan.stat_mult == 1.0 {
        return Cow::Borrowed(enemy);
    }
    let stat = |v: i32| (v as f32 * plan.stat_mult) as i32;
    let mut out = enemy.clone();
    out.hp = ((enemy.hp as f32 * plan.hp_mult) as u32).max(1);
    out.combat_stats.attack_bonus = stat(enemy.combat_stats.attack_bonus);
    out.combat_stats.strength_bonus = stat(enemy.combat_stats.strength_bonus);
    let d = &mut out.defensive_stats;
    d.attack_defense = stat(enemy.defensive_stats.attack_defense);
    d.strength_defense = stat(enemy.defensive_stats.strength_defense);
    d.ranged_defense = stat(enemy.defensive_stats.ranged_defense);
    d.magic_defense = stat(enemy.defensive_stats.magic_defense);
    Cow::Owned(out)
}

/// The strength label of the floor: `round((hp_mult - 1) * 100)`, never negative.
#[expect(
    clippy::cast_possible_truncation,
    reason = "Kotlin parity: `roundToInt()` of a small percentage"
)]
pub fn enemy_strength_pct(plan: &TowerFloor<'_>) -> i32 {
    ((plan.hp_mult - 1.0) * 100.0).round() as i32
}
