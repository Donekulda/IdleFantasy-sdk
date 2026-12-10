//! Seeded streams, integer chances, entropy blending, chaos intervention and unbiased ranges.

#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "test statistics: counts are far below the limits"
)]

use if_content::Content;
use if_core::economy::sigil::sigil_scaled_qty;
use if_core::rng::{
    Chance, ChanceRoll, ChanceScale, ChanceVars, ChaosSetting, Domain, Entropy, Favours, Rng,
    RngState, Rolls, SeededRng, WeightedEntry, WeightedTable, blend_chance, chaos_chance,
};
use proptest::prelude::*;

const S: ChanceScale = ChanceScale::DEFAULT;

fn chance(units: u32) -> Chance {
    Chance::from_units(units, S)
}

fn draws(mut rng: SeededRng) -> Vec<u64> {
    (0..4).map(|_| rng.next_u64()).collect()
}

fn rolls(rng: &mut SeededRng, entropy: u32) -> Rolls<'_> {
    let vars = ChanceVars::default();
    Rolls::new(rng, &vars, Entropy::new(entropy, S))
}

/// Share of `n` draws for which `f` holds.
fn rate(n: u32, mut f: impl FnMut() -> bool) -> f64 {
    f64::from((0..n).filter(|_| f()).count() as u32) / f64::from(n)
}

#[test]
fn shipped_variables_match_the_defaults() {
    assert_eq!(
        ChanceVars::from_content(&Content::embedded().unwrap()),
        ChanceVars::default()
    );
}

#[test]
fn the_same_seed_gives_the_same_stream_and_forks_are_independent() {
    let a = SeededRng::fork(7, Domain::Session, 0);
    assert_eq!(
        draws(a.clone()),
        draws(SeededRng::fork(7, Domain::Session, 0))
    );
    for other in [
        SeededRng::fork(8, Domain::Session, 0),
        SeededRng::fork(7, Domain::Settlement, 0),
        SeededRng::fork(7, Domain::Session, 1),
    ] {
        assert_ne!(draws(a.clone()), draws(other));
    }
}

/// A stored seed must mean the same on every platform and version: changing these values breaks saves.
#[test]
fn the_stream_of_a_seed_never_changes() {
    let mut rng = SeededRng::fork(1, Domain::Session, 0);
    assert_eq!(
        [rng.next_u64(), rng.next_u64()],
        [8_951_288_373_964_894_712, 18_222_744_670_876_119_108]
    );
}

#[test]
fn session_streams_count_up_and_day_streams_follow_the_world_seed() {
    let mut state = RngState::new(7);
    assert_eq!(
        draws(state.session_stream()),
        draws(SeededRng::fork(7, Domain::Session, 0))
    );
    assert_eq!(
        draws(state.session_stream()),
        draws(SeededRng::fork(7, Domain::Session, 1))
    );
    assert_eq!(state.stream_counter(), 2);

    let own = state.day_stream(Domain::DailyQuests, 100);
    assert_eq!(
        draws(own),
        draws(SeededRng::fork(7, Domain::DailyQuests, 100))
    );
    state.world_seed = Some(99);
    let shared = state.day_stream(Domain::DailyQuests, 100);
    assert_eq!(
        draws(shared),
        draws(SeededRng::fork(99, Domain::DailyQuests, 100))
    );
}

#[test]
fn content_chances_round_to_units_and_never_become_certain_or_impossible() {
    let units = |v| Chance::from_f64(v, S).unwrap().chance.units();
    assert_eq!(
        [units(0.0), units(1.0), units(0.0002), units(0.25)],
        [0, 10_000, 2, 2_500]
    );
    let tiny = Chance::from_f64(0.000_001, S).unwrap();
    assert!(tiny.clamped && tiny.chance.units() == 1);
    let near = Chance::from_f64(0.999_999, S).unwrap();
    assert!(near.clamped && near.chance.units() == 9_999);
    for bad in [-0.1, 1.1, f64::NAN, f64::INFINITY] {
        assert!(Chance::from_f64(bad, S).is_err(), "{bad}");
    }
}

#[test]
fn entropy_pulls_a_chance_toward_one_half_but_not_zero_or_one() {
    let half = Entropy::new(5_000, S);
    assert_eq!(blend_chance(chance(2), half, S), chance(2_501));
    assert_eq!(blend_chance(chance(1_000), Entropy::NONE, S), chance(1_000));
    let full = Entropy::new(10_000, S);
    assert_eq!(blend_chance(chance(1_000), full, S), chance(5_000));
    for e in [Entropy::NONE, half, full] {
        assert_eq!(blend_chance(chance(0), e, S), chance(0));
        assert_eq!(blend_chance(chance(10_000), e, S), chance(10_000));
    }
}

#[test]
fn never_and_always_stay_exact_and_draw_nothing() {
    let mut rng = SeededRng::fork(1, Domain::Session, 0);
    let untouched = draws(rng.clone());
    let mut r = rolls(&mut rng, 10_000);
    assert!(!r.chance(chance(0)));
    assert!(r.chance(chance(10_000)));
    assert_eq!(r.range(3, 3), 3);
    assert!(!r.fraction(0, 7));
    assert!(r.fraction(7, 7));
    assert_eq!(draws(rng), untouched);
}

#[test]
fn a_chance_comes_up_at_its_blended_rate() {
    let mut rng = SeededRng::fork(2, Domain::Session, 0);
    let mut plain = rolls(&mut rng, 0);
    let p = rate(100_000, || plain.chance(chance(1_000)));
    // Three standard deviations of 100 000 draws at 10 % is 0.0028.
    assert!((0.097..=0.103).contains(&p), "{p}");
    let mut full = rolls(&mut rng, 10_000);
    let p = rate(100_000, || full.chance(chance(1_000)));
    assert!((0.495..=0.505).contains(&p), "{p}");
}

#[test]
fn the_rounding_roll_ignores_entropy() {
    let mut rng = SeededRng::fork(3, Domain::Session, 0);
    let mut r = rolls(&mut rng, 10_000);
    let p = rate(100_000, || r.fraction(15, 100));
    assert!((0.145..=0.155).contains(&p), "{p}");
}

#[test]
fn a_single_drop_with_a_sigil_gains_an_extra_at_about_the_stone_percentage() {
    // Port of Android `SigilScaledQtyTest`: 100 000 draws, extra rate in 0.14..0.16 for (1, 1.15).
    let mut rng = SeededRng::fork(4, Domain::Session, 0);
    let p = rate(100_000, || {
        let u = (rng.next_u64() >> 11) as f64 / (1_u64 << 53) as f64;
        sigil_scaled_qty(1, 1.15, u) == 2
    });
    assert!((0.14..=0.16).contains(&p), "{p}");
}

fn entry(
    outcome: &'static str,
    weight: u32,
    exclusive: Option<&str>,
) -> WeightedEntry<&'static str> {
    WeightedEntry {
        outcome,
        weight,
        exclusive: exclusive.map(str::to_owned),
    }
}

fn table(
    chaos: ChaosSetting,
    entries: Vec<WeightedEntry<&'static str>>,
) -> WeightedTable<&'static str> {
    WeightedTable { entries, chaos }
}

fn spawns() -> WeightedTable<&'static str> {
    table(
        ChaosSetting::Default,
        vec![
            entry("a", 8, None),
            entry("b", 1, None),
            entry("c", 1, None),
            entry("never", 0, None),
        ],
    )
}

/// Counts of the first outcome and how many picks had an extra one.
fn pick_many(
    entropy: u32,
    t: &WeightedTable<&'static str>,
    cap: u32,
) -> (Vec<(&'static str, f64)>, f64) {
    const N: u32 = 100_000;
    let mut rng = SeededRng::fork(5, Domain::Session, 0);
    let mut r = rolls(&mut rng, entropy);
    let mut firsts = std::collections::BTreeMap::new();
    let mut with_extra = 0_u32;
    for _ in 0..N {
        let picks = r.pick(t, cap).unwrap();
        *firsts.entry(*picks.first).or_insert(0_u32) += 1;
        assert!(picks.extra.len() <= cap as usize);
        assert!(
            !picks.extra.contains(&picks.first),
            "drawn without replacement"
        );
        with_extra += u32::from(!picks.extra.is_empty());
    }
    let share = |n| f64::from(n) / f64::from(N);
    (
        firsts.into_iter().map(|(k, n)| (k, share(n))).collect(),
        share(with_extra),
    )
}

#[test]
fn picks_follow_the_weights_and_entropy_flattens_them() {
    let (firsts, extra) = pick_many(0, &spawns(), 5);
    assert_eq!(extra, 0.0, "no chaos intervention at entropy 0");
    assert_eq!(firsts.len(), 3, "weight 0 is never picked");
    assert!((0.79..=0.81).contains(&firsts[0].1), "{firsts:?}");

    // At full entropy every entry with a weight is equally likely.
    let (firsts, _) = pick_many(10_000, &spawns(), 5);
    assert_eq!(firsts.len(), 3);
    for (name, p) in firsts {
        assert!((0.32..=0.35).contains(&p), "{name}: {p}");
    }
}

#[test]
fn chaos_intervention_follows_the_curve_and_the_table_and_the_cap() {
    let vars = ChanceVars::default();
    let half = Entropy::new(5_000, S);
    assert_eq!(chaos_chance(half, vars.chaos_max, S), chance(1_250));

    let (_, extra) = pick_many(5_000, &spawns(), 5);
    assert!((0.12..=0.13).contains(&extra), "{extra}");
    assert_eq!(pick_many(5_000, &spawns(), 0).1, 0.0, "shared cap used up");
    let off = table(ChaosSetting::Off, spawns().entries);
    assert_eq!(pick_many(5_000, &off, 5).1, 0.0);
    let none = table(ChaosSetting::MaxExtra(0), spawns().entries);
    assert_eq!(pick_many(5_000, &none, 5).1, 0.0);
}

#[test]
fn an_extra_from_an_exclusive_group_already_picked_is_dropped() {
    let t = table(
        ChaosSetting::MaxExtra(3),
        vec![entry("a", 1, Some("boss")), entry("b", 1, Some("boss"))],
    );
    assert_eq!(pick_many(10_000, &t, 5).1, 0.0);
}

#[test]
fn a_table_without_weight_picks_nothing() {
    let mut rng = SeededRng::fork(6, Domain::Session, 0);
    let t = table(ChaosSetting::Default, vec![entry("a", 0, None)]);
    assert!(rolls(&mut rng, 0).pick(&t, 1).is_none());
}

proptest! {
    #[test]
    fn blending_stays_between_the_chance_and_one_half(p in 0_u32..=10_000, e in 0_u32..=10_000) {
        let b = blend_chance(chance(p), Entropy::new(e, S), S).units();
        prop_assert!(b >= p.min(5_000) && b <= p.max(5_000));
    }

    #[test]
    fn range_stays_inside_its_bounds(seed: u64, a: i64, b: i64) {
        let (min, max) = (a.min(b), a.max(b));
        let mut rng = SeededRng::fork(seed, Domain::Session, 0);
        let n = rolls(&mut rng, 0).range(min, max);
        prop_assert!(n >= min && n <= max);
    }
}

#[test]
fn a_declared_roll_draws_like_its_chance_until_luck_exists() {
    let mut a = SeededRng::fork(8, Domain::Session, 0);
    let mut b = a.clone();
    for favours in [None, Some(Favours::First), Some(Favours::Second)] {
        let roll = ChanceRoll {
            chance: chance(3_000),
            favours,
        };
        assert_eq!(
            rolls(&mut a, 0).roll(roll),
            rolls(&mut b, 0).chance(roll.chance)
        );
    }
}
