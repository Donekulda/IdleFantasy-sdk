//! Sigil Stone loot quantity scaling.
//!
//! Origin: Android `repository/PlayerRepository.kt` `sigilScaledQty` (issue #2035). A stone gives "+5% per stone"
//! on collected loot; the fractional part of the scaled quantity is the chance of one extra item, so the expected
//! value is `qty * mult` at every stack size and a single drop is not rounded away.

/// `qty` scaled by a sigil multiplier, with the fractional part rolled as the chance of one extra item.
///
/// `u` is a uniform roll in `[0.0, 1.0)`; the caller owns the RNG (the `Rng` port arrives in Phase 3). The roll is
/// ignored when `qty * mult` is a whole number. The comparison is strict (`u < fraction`), as in Kotlin. The result
/// is never below `qty`, and the function never panics: an infinite multiplier saturates at `u32::MAX` and a NaN one
/// returns `qty`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Kotlin parity: the saturating `as u32` stands in for `toInt()`"
)]
pub fn sigil_scaled_qty(qty: u32, mult: f64, u: f64) -> u32 {
    let scaled = f64::from(qty) * mult;
    // `as` saturates at `u32::MAX` and maps NaN to 0, like Kotlin's `toInt()` (up to the narrower range, see the proposal).
    let whole = scaled as u32;
    let extra = u32::from(u < scaled - f64::from(whole));
    whole.saturating_add(extra).max(qty)
}
