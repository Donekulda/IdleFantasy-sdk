//! Modifiers: one tested way to combine multipliers, bonuses and penalties from every source.
//!
//! Origin: the ~30 scattered accessors of Android's `BoostRepository` and friends (see the modifiers proposal).
//! Here a [`ModifierStack`] holds terms and resolves one [`ModifierKind`] with a fixed composition order, so the
//! Bonuses screen and the simulation cannot disagree. No clock and no RNG: timed sources are decided by whoever
//! builds the stack.

mod attribution;
mod gear;
pub mod heirloom;
mod kind;
mod sets;
mod stack;
pub mod tool;

pub use attribution::{CoinAttribution, SourcePortion, attribute_coins, blessing_xp_percent};
pub use gear::gear_modifiers;
pub(crate) use gear::term;
pub use if_content::{CombatStat, ModifierKind, ModifierOp};
pub use kind::{KindSpec, ValueUnit, kind_spec};
pub use sets::{
    EquippedItem, GearModifierView, InactiveReason, SetCache, SetEvaluation, SetIndex, SetView,
    ThresholdView, set_modifiers, set_views,
};
pub use stack::{
    ClampSide, Modifier, ModifierContext, ModifierScope, ModifierSource, ModifierStack, Op, Origin,
    Provenance, Resolved, SkipReason, TraceStep,
};
