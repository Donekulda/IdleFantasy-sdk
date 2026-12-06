#![forbid(unsafe_code)]

//! Idle Fantasy rules: pure, deterministic game maths with no IO, clock or global RNG.

pub mod economy;
pub mod modifiers;
pub mod sim;
pub mod skills;
