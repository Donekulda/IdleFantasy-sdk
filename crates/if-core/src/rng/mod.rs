//! Seeded randomness (ADR 0009): the [`Rng`] port, forked streams, integer chances, entropy and chaos intervention.
//!
//! No roll uses floating point. Content writes chances as `0.0..=1.0`; they become [`Chance`] units of the save's
//! [`ChanceScale`] before any roll. The algorithm (`rand_pcg::Pcg64Mcg`) is fixed: changing it changes what a stored
//! seed means.

mod chance;
mod rolls;
mod seed;

pub use chance::{Chance, ChanceError, ChanceScale, ChanceVars, Converted, Entropy};
pub use rolls::{
    ChanceRoll, ChaosSetting, Favours, Picks, Rolls, WeightedEntry, WeightedTable, blend_chance,
    chaos_chance,
};
pub use seed::{Domain, RngState, SeededRng};

/// A source of random bits. Everything else is built on [`next_u64`](Rng::next_u64).
pub trait Rng {
    fn next_u64(&mut self) -> u64;

    /// An unbiased draw in `0..n`, by rejection sampling.
    ///
    /// # Panics
    /// When `n` is 0.
    fn below(&mut self, n: u64) -> u64 {
        assert!(n > 0, "there is no number below 0");
        // The first value that would make the remainders uneven.
        let rejected_from = n.wrapping_neg() % n;
        loop {
            let draw = self.next_u64();
            if draw >= rejected_from {
                return draw % n;
            }
        }
    }
}
