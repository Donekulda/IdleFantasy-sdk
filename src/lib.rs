//! Idle Fantasy SDK facade: re-exports the workspace crates so clients depend on `sdk` alone.

pub use if_content as content;
pub use if_content::{
    CombatStyle, Content, ContentError, ContentSource, EquipSlot, MercenaryStyle, ValidationIssue,
    ValidationReport,
};
pub use if_core::*;

// The rules modules (`skills`, `modifiers`, `sim`, `economy`) come from the glob above, so a client writes
// `sdk::skills::xp::xp_for_level` and `sdk::content::Content`, never the member-crate names.

/// The version of the SDK facade crate (the workspace version), for clients that show or log it.
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
