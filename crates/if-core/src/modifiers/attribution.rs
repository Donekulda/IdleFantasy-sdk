//! Bonus attribution: how much of a collected bonus each source is responsible for.
//!
//! Origin: Android `HomeViewModel.splitCoinBonus` and `SkillsViewModel.blessingXpPercent` (issue #1941), generalised from the
//! fixed (blessing, pet) pair to any number of sources. The stack composes in `f64` and rounds to 9 decimals, which cannot
//! reproduce Android's `f32` product and truncation byte for byte, so attribution works on the per-source `f32` factors.

use super::stack::{ModifierContext, ModifierSource};

/// One source's share of a bonus, in the consumer's integer unit (coins).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SourcePortion {
    pub source: ModifierSource,
    pub amount: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoinAttribution {
    /// Coins before any bonus.
    pub combined: i64,
    /// What the player is paid: `combined + sum of the portions`.
    pub total: i64,
    /// One portion per source, in the order the factors were given (source-rank order).
    pub portions: Vec<SourcePortion>,
}

/// Splits a coin bonus between its sources.
///
/// `terms` are the resolved `Mul` factors of the coins kind, one per source, in source-rank order. With `P_i` the `f32`
/// running product of the first `i` factors (`P_0 = 1.0`), source `i` gets
/// `trunc(combined * P_i) - trunc(combined * P_{i-1})`, so `combined + sum(portions) == total` for any number of sources
/// and the total equals what the settlement pays. For the pair (blessing, pet) this is Kotlin's `splitCoinBonus`: the
/// blessing portion is `trunc(c * b) - c`, and the pet portion is the remainder, which also carries the blessing-times-pet
/// cross term and the truncation difference.
///
/// Arithmetic follows Kotlin: `f32` product, widened to `f64` for the multiplication, truncated toward zero (`as i64`
/// saturates and maps NaN to 0, like `toLong`).
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "Kotlin parity: `toDouble()` of the coins and the saturating `toLong()` of the product"
)]
pub fn attribute_coins(combined: i64, terms: &[(ModifierSource, f32)]) -> CoinAttribution {
    let paid = |product: f32| (combined as f64 * f64::from(product)) as i64;
    let mut product = 1.0_f32;
    let mut before = paid(product);
    let portions = terms
        .iter()
        .map(|&(source, factor)| {
            product *= factor;
            let after = paid(product);
            let portion = SourcePortion {
                source,
                amount: after - before,
            };
            before = after;
            portion
        })
        .collect();
    CoinAttribution {
        combined,
        total: before,
        portions,
    }
}

/// The "+N% blessing" label of a skill row: 0 for an ironman or on the Elder Isle, else `(church_mult - 1) * 100`
/// rounded in `f32`.
///
/// Android: `((churchMult - 1) * 100).roundToInt()`. Rounding matters: `1.05f - 1` is `0.04999995`, so truncation would show
/// 4 where the player expects 5. Kotlin's `roundToInt` throws on NaN; here NaN gives 0 (the church multiplier is always
/// finite, so the case is unreachable).
#[expect(
    clippy::cast_possible_truncation,
    reason = "Kotlin parity: `roundToInt()`; the percentage of a finite multiplier fits in i32"
)]
pub fn blessing_xp_percent(ctx: &ModifierContext, church_mult: f32) -> i32 {
    if ctx.ironman || ctx.on_elder_isle {
        0
    } else {
        ((church_mult - 1.0) * 100.0).round() as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLESSING: ModifierSource = ModifierSource::Blessing;
    const PET: ModifierSource = ModifierSource::Pet;

    fn amounts(a: &CoinAttribution) -> Vec<i64> {
        a.portions.iter().map(|p| p.amount).collect()
    }

    #[test]
    fn no_terms_pay_the_combined_coins_and_have_no_portions() {
        let a = attribute_coins(1000, &[]);
        assert_eq!((a.combined, a.total), (1000, 1000));
        assert!(a.portions.is_empty());
    }

    #[test]
    fn the_cross_term_goes_to_the_later_source() {
        // 1.5 * 1.25 = 1.875: blessing 500, pet 375 (not 250), total 1875.
        let a = attribute_coins(1000, &[(BLESSING, 1.5), (PET, 1.25)]);
        assert_eq!(amounts(&a), [500, 375]);
        assert_eq!(a.total, 1875);
    }

    #[test]
    fn portions_keep_the_sources_in_the_order_given() {
        let a = attribute_coins(1000, &[(BLESSING, 1.1), (PET, 1.1)]);
        let sources: Vec<_> = a.portions.iter().map(|p| p.source).collect();
        assert_eq!(sources, [BLESSING, PET]);
    }

    #[test]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "mirrors the Kotlin `toLong()`"
    )]
    fn three_sources_add_up_to_the_total() {
        let terms = [
            (BLESSING, 1.5),
            (PET, 1.1),
            (ModifierSource::Prestige, 1.25),
        ];
        let a = attribute_coins(999, &terms);
        assert_eq!(
            a.combined + a.portions.iter().map(|p| p.amount).sum::<i64>(),
            a.total
        );
        let product = 1.5_f32 * 1.1 * 1.25;
        assert_eq!(a.total, (999.0_f64 * f64::from(product)) as i64);
    }

    #[test]
    fn the_nan_and_saturation_edges_follow_kotlin_to_long() {
        let a = attribute_coins(1000, &[(BLESSING, f32::NAN)]);
        assert_eq!(a.total, 0);
        let a = attribute_coins(i64::MAX, &[(BLESSING, 2.0)]);
        assert_eq!(a.total, i64::MAX);
    }

    #[test]
    fn blessing_percent_is_zero_for_ironman_and_isle() {
        let base = ModifierContext::default();
        let ironman = ModifierContext {
            ironman: true,
            ..base
        };
        let isle = ModifierContext {
            on_elder_isle: true,
            ..base
        };
        assert_eq!(blessing_xp_percent(&ironman, 1.5), 0);
        assert_eq!(blessing_xp_percent(&isle, 1.5), 0);
        assert_eq!(blessing_xp_percent(&base, 1.5), 50);
        assert_eq!(blessing_xp_percent(&base, 1.0), 0);
    }

    #[test]
    fn blessing_percent_rounds_instead_of_truncating() {
        // 1.05f - 1 = 0.04999995; truncation would give 4.
        assert_eq!(blessing_xp_percent(&ModifierContext::default(), 1.05), 5);
    }

    #[test]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the narrowing round trip is what is tested"
    )]
    fn f32_factors_survive_the_trip_through_the_stacks_f64() {
        for factor in [1.05_f32, 1.1, 1.37, 1.25, 1.5, 1.0 + 0.08 * 1.5] {
            assert_eq!(f64::from(factor) as f32, factor);
        }
    }
}
