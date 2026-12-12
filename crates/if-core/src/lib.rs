//! Idle Fantasy rules: pure, deterministic game maths with no IO, clock or global RNG.

// State and content lookups return errors; see the `error` module.
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

pub mod active;
pub mod economy;
pub mod error;
pub mod integrity;
pub mod modifiers;
pub mod rng;
pub mod sim;
pub mod skills;
pub mod state;
pub mod time;

/// A whole number variable that fits a `u32`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "range and fraction are checked first"
)]
fn count(content: &if_content::Content, name: &str) -> Option<u32> {
    content
        .variable(name)
        .filter(|n| (0.0..=f64::from(u32::MAX)).contains(n) && n.fract() == 0.0)
        .map(|n| n as u32)
}
