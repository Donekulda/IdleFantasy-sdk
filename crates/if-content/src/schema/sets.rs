//! Equipment sets (`equipment_sets.json`, ADR 0003): bonuses for wearing several matching pieces.

use serde::{Deserialize, Serialize};

use super::{EquipmentSetId, GearModifier, ItemId, Tag};
use crate::Requirement;

/// One equipment set. An unmet `requires` makes the set contribute nothing, but its pieces still count for other
/// sets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EquipmentSetData {
    /// Text key of the set name (content stores keys only).
    pub name: EquipmentSetId,
    pub selector: SetSelector,
    /// Gate of this set (ADR 0002).
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
    #[serde(default)]
    pub stacking: SetStacking,
    /// The bonus thresholds, strictly increasing in `pieces`. (Called thresholds, not tiers: "tier" already means
    /// tool tiers and prestige tiers.)
    pub thresholds: Vec<BonusThreshold>,
}

/// Which equipped items count as pieces: **either** an explicit item list (a named set) **or** a list of tags
/// that an item must all carry (a generic set); the validator rejects both or neither.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetSelector {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<ItemId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<Tag>,
}

/// How the rows of one set combine. It never reaches across sets.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetStacking {
    /// Every reached threshold applies; each row holds only its increment.
    #[default]
    Cumulative,
    /// Only the highest reached threshold applies; its values are totals.
    Highest,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BonusThreshold {
    /// Pieces needed for this row.
    pub pieces: u32,
    pub modifiers: Vec<GearModifier>,
}
