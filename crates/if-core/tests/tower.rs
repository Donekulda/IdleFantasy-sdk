//! Tower floors and scaling against the shipped `tower.json` and `enemies.json`.

#![allow(
    clippy::disallowed_methods,
    reason = "reads the shipped content files as a fixture"
)]

use std::borrow::Cow;

use if_content::Content;
use if_core::sim::tower::{
    enemy_strength_pct, floor_plan, hp_scaling_mult, scale_enemy, scaling_progress,
    stat_scaling_mult,
};

fn keys(c: &Content, floor: u32) -> Vec<(String, u32)> {
    floor_plan(&c.tower, floor)
        .spawns
        .iter()
        .map(|s| (s.enemy.to_string(), s.weight))
        .collect()
}

#[test]
fn floors_pick_their_tier() {
    let c = Content::embedded().unwrap();
    let first = keys(&c, 1);
    assert_eq!(
        first,
        [
            ("goblin".to_owned(), 40),
            ("skeleton".to_owned(), 30),
            ("zombie".to_owned(), 30)
        ]
    );
    assert_eq!(keys(&c, 20), first);
    assert_eq!(keys(&c, 0), first); // not started counts as floor 1
    assert_eq!(keys(&c, 21)[0].0, "orc_warrior");
    assert_eq!(keys(&c, 40)[0].0, "orc_warrior");
    assert_eq!(keys(&c, 41)[0].0, "cave_troll");
    assert_eq!(keys(&c, 60)[0].0, "cave_troll");
    assert_eq!(keys(&c, 61)[0].0, "forge_demon");
    assert_eq!(keys(&c, 80)[0].0, "forge_demon");
    assert_eq!(keys(&c, 81)[0].0, "void_stalker");
    assert_eq!(keys(&c, 100)[0].0, "void_stalker");
    let top = keys(&c, 101);
    assert_eq!(
        top,
        [
            ("void_archon".to_owned(), 35),
            ("eternal_sentinel".to_owned(), 35),
            ("abyssal_lord".to_owned(), 30)
        ]
    );
    for floor in [250, 10_000, u32::MAX] {
        assert_eq!(keys(&c, floor), top, "{floor}");
    }
}

#[test]
fn multipliers_follow_the_progress() {
    let c = Content::embedded().unwrap();
    let t = &c.tower;
    assert_eq!(scaling_progress(t, 100), 0.0);
    assert_eq!(hp_scaling_mult(t, 1), 1.0);
    assert_eq!(hp_scaling_mult(t, 100), 1.0);
    assert_eq!(hp_scaling_mult(t, 175), 5.5);
    assert_eq!(hp_scaling_mult(t, 250), 10.0);
    assert_eq!(hp_scaling_mult(t, 1000), 10.0);
    let half = 75.0_f32 / 150.0_f32;
    assert_eq!(stat_scaling_mult(t, 175), 1.0 + half * 0.3_f32);
    assert_eq!(stat_scaling_mult(t, 250), 1.0 + 1.0_f32 * 0.3_f32);
}

#[test]
fn the_floor_dungeon_numbers() {
    let c = Content::embedded().unwrap();
    assert_eq!(floor_plan(&c.tower, 1).recommended_level, 2);
    assert_eq!(floor_plan(&c.tower, 100).recommended_level, 200);
    assert_eq!(floor_plan(&c.tower, 101).recommended_level, 200);
    assert_eq!(floor_plan(&c.tower, u32::MAX).recommended_level, 200);
    assert_eq!(floor_plan(&c.tower, 7).encounter_rate, 0.65);
    assert_eq!(floor_plan(&c.tower, 0), floor_plan(&c.tower, 1));
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "the expected stats mirror the Kotlin Float scaling and `toInt()`"
)]
fn enemies_scale_one_at_a_time_from_floor_101() {
    let c = Content::embedded().unwrap();
    let archon = &c.enemies["void_archon"];
    let at = |floor| scale_enemy(&floor_plan(&c.tower, floor), archon).into_owned();
    assert_eq!(archon.hp, 320);
    // up to floor 100 nothing changes (and nothing is copied)
    assert!(matches!(
        scale_enemy(&floor_plan(&c.tower, 100), archon),
        Cow::Borrowed(_)
    ));
    assert_eq!(at(101).hp, 339); // 320 * (1 + 9/150) = 339.2, truncated
    assert_eq!(at(175).hp, 1760);
    assert_eq!(at(250).hp, 3200);
    assert_eq!(c.enemies["eternal_sentinel"].hp, 400);
    let sentinel = scale_enemy(&floor_plan(&c.tower, 250), &c.enemies["eternal_sentinel"]);
    assert_eq!(sentinel.hp, 4000);
    let lord = scale_enemy(&floor_plan(&c.tower, 250), &c.enemies["abyssal_lord"]);
    assert_eq!(lord.hp, 3500);
    // levels never change; stats grow by the stat multiplier, truncated
    for floor in [101, 175, 250] {
        let s = at(floor);
        assert_eq!(
            s.combat_stats.attack_level,
            archon.combat_stats.attack_level
        );
        let m = floor_plan(&c.tower, floor).stat_mult;
        assert_eq!(
            s.combat_stats.attack_bonus,
            (archon.combat_stats.attack_bonus as f32 * m) as i32
        );
        assert_eq!(
            s.defensive_stats.magic_defense,
            (archon.defensive_stats.magic_defense as f32 * m) as i32
        );
    }
}

#[test]
fn an_enemy_without_hit_points_scales_to_one() {
    let c = Content::embedded().unwrap();
    let mut e = c.enemies["void_archon"].clone();
    e.hp = 0;
    assert_eq!(scale_enemy(&floor_plan(&c.tower, 250), &e).hp, 1);
}

#[test]
fn strength_label() {
    let c = Content::embedded().unwrap();
    let pct = |f| enemy_strength_pct(&floor_plan(&c.tower, f));
    assert_eq!(pct(100), 0);
    assert_eq!(pct(175), 450);
    assert_eq!(pct(250), 900);
    assert_eq!(pct(0), 0);
    assert!((1..=300).all(|f| pct(f) >= 0));
}

#[test]
fn hand_derived_void_archon_at_floor_175() {
    let c = Content::embedded().unwrap();
    let s = scale_enemy(&floor_plan(&c.tower, 175), &c.enemies["void_archon"]);
    let got = (
        s.combat_stats.attack_bonus,
        s.combat_stats.strength_bonus,
        s.defensive_stats.attack_defense,
        s.defensive_stats.strength_defense,
        s.defensive_stats.ranged_defense,
        s.defensive_stats.magic_defense,
    );
    assert_eq!(got, (138, 92, 92, 80, 115, 115));
}

/// Parity with the Kotlin dump described in `fixtures/android/README.md` ("Tower scaling dump"). Ignored until
/// `fixtures/android/tower_scaling.json` is generated from the Android code.
#[test]
#[ignore = "needs fixtures/android/tower_scaling.json from the Android reference"]
fn tower_hp_scaling_matches_the_android_dump() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/android/tower_scaling.json"
    );
    let raw = std::fs::read_to_string(path)
        .expect("generate the dump first, see fixtures/android/README.md");
    let dump: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let c = Content::embedded().unwrap();
    let floors = dump["hp_mult"].as_object().unwrap();
    assert_eq!(floors.len(), 301, "floors 0..=300");
    for (floor, expected) in floors {
        let floor: u32 = floor.parse().unwrap();
        let expected: f32 = expected.to_string().parse().unwrap();
        assert_eq!(
            hp_scaling_mult(&c.tower, floor).to_bits(),
            expected.to_bits(),
            "floor {floor}"
        );
    }
}
