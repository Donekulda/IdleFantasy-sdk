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
