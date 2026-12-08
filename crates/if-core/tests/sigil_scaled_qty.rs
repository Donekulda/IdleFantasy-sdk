//! `SigilScaledQtyTest` (Android `inspiration/android` @ `acb5e303`), mapped to explicit rolls `u`.
//! The statistical case ("single drop gains an extra at roughly the stone percentage", 100,000 draws)
//! waits for the Phase 3 `Rng` port; the boundary cases here pin the exact comparison instead.

use if_core::economy::sigil::sigil_scaled_qty;
use proptest::prelude::*;

#[test]
fn single_drop_gains_an_extra_only_below_the_fraction() {
    // 1 * 1.15 = 1.15 and the fraction in f64 is 0.1499999999999999.
    let fraction = 1.15_f64 - 1.0;
    assert_eq!(sigil_scaled_qty(1, 1.15, 0.0), 2);
    assert_eq!(sigil_scaled_qty(1, 1.15, 0.14), 2);
    assert_eq!(sigil_scaled_qty(1, 1.15, 0.15), 1);
    assert_eq!(sigil_scaled_qty(1, 1.15, 0.999), 1);
    // The comparison is strict, as Kotlin's `nextDouble() < scaled - whole`.
    assert_eq!(sigil_scaled_qty(1, 1.15, fraction), 1);
    assert_eq!(
        sigil_scaled_qty(1, 1.15, f64::from_bits(fraction.to_bits() - 1)),
        2
    );
}

#[test]
fn result_is_the_whole_part_or_one_more_and_never_below_base() {
    // 2 * 1.25 = 2.5, exact in binary: an extra below 0.5.
    for u in [0.0, 0.25, 0.49, 0.499_999_9] {
        assert_eq!(sigil_scaled_qty(2, 1.25, u), 3, "u = {u}");
    }
    for u in [0.5, 0.51, 0.75, 0.999] {
        assert_eq!(sigil_scaled_qty(2, 1.25, u), 2, "u = {u}");
    }
}

#[test]
fn whole_multiples_need_no_roll() {
    for u in [0.0, 0.5, 0.999] {
        assert_eq!(sigil_scaled_qty(2, 2.0, u), 4);
        assert_eq!(sigil_scaled_qty(10, 2.0, u), 20);
    }
}

#[test]
fn large_stacks_keep_the_full_percentage() {
    // 200 * 1.10 = 220.00000000000003: the fraction is 2.842170943040401e-14.
    let fraction = 200.0_f64 * 1.10 - 220.0;
    assert_eq!(fraction, 2.842_170_943_040_401e-14);
    assert_eq!(sigil_scaled_qty(200, 1.10, 0.0), 221);
    assert_eq!(sigil_scaled_qty(200, 1.10, 1e-14), 221);
    assert_eq!(sigil_scaled_qty(200, 1.10, fraction), 220);
    assert_eq!(sigil_scaled_qty(200, 1.10, 3e-14), 220);
    assert_eq!(sigil_scaled_qty(200, 1.10, 0.9), 220);
}

#[test]
fn degenerate_inputs_never_panic_and_never_go_below_base() {
    assert_eq!(sigil_scaled_qty(5, 1.0, 0.3), 5);
    assert_eq!(sigil_scaled_qty(10, 0.5, 0.0), 10);
    assert_eq!(sigil_scaled_qty(0, 1.5, 0.0), 0);
    assert_eq!(sigil_scaled_qty(7, f64::NAN, 0.0), 7);
    assert_eq!(sigil_scaled_qty(7, f64::INFINITY, 0.0), u32::MAX);
    assert_eq!(sigil_scaled_qty(u32::MAX, 2.0, 0.0), u32::MAX);
}

proptest! {
    #[test]
    fn result_is_between_base_and_one_past_the_scaled_value(
        qty in 0u32..1_000_000,
        stones in 0u32..=8,
        u in 0.0f64..1.0,
    ) {
        let mult = 1.0 + 0.05 * f64::from(stones);
        let got = sigil_scaled_qty(qty, mult, u);
        let scaled = f64::from(qty) * mult;
        prop_assert!(got >= qty);
        prop_assert!(f64::from(got) >= scaled.floor());
        prop_assert!(f64::from(got) <= scaled.floor() + 1.0);
    }

    #[test]
    fn a_larger_roll_never_gives_more(qty in 0u32..100_000, stones in 0u32..=8, a in 0.0f64..1.0, b in 0.0f64..1.0) {
        let mult = 1.0 + 0.05 * f64::from(stones);
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        prop_assert!(sigil_scaled_qty(qty, mult, lo) >= sigil_scaled_qty(qty, mult, hi));
    }
}
