//! Serde types for every game-data JSON file, mirroring the Android `data/json/*.kt` models.
//!
//! Unknown keys are ignored (forward compatible); missing required keys are errors. Fields the Kotlin
//! models default carry `#[serde(default)]` with the same default.

mod combat;
mod economy;
mod modifiers;
mod quests;
mod registry;
mod seasonal;
mod sets;
mod skills;
mod sphere;
mod variables;
mod world;

pub use crate::id::*;
pub use combat::*;
pub use economy::*;
pub use modifiers::*;
pub use quests::*;
pub use registry::*;
pub use seasonal::*;
pub use sets::*;
pub use skills::*;
pub use sphere::*;
pub use variables::*;
pub use world::*;

/// A key that has no typed ID: free-form names such as flags, progress ids inside an entry, and the key of an entry in a
/// table that is only known at run time (`Requirement::Entry`). Entries of known tables use the typed IDs of ADR 0006.
pub type Key = String;

/// A free-form descriptive tag on an entry (open vocabulary, unlike the closed `traits`).
pub type Tag = String;

pub(crate) fn one() -> u32 {
    1
}

pub(crate) fn one_f32() -> f32 {
    1.0
}

pub(crate) fn max_level() -> u32 {
    99
}

pub(crate) fn emoji_fire() -> String {
    "🔥".to_owned()
}
