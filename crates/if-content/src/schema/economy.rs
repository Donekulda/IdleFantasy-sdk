use crate::KeyMap;
use crate::Requirement;

use serde::{Deserialize, Serialize};

use super::{
    BuildingId, CarnivalPrizeId, HouseItemId, ItemId, Key, SkillId, TradeRouteId, XpRange,
};

/// One shop category of `marketplace.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarketplaceCategory {
    pub category_name: String,
    pub description: String,
    pub items: KeyMap<ItemId, MarketplaceItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarketplaceItem {
    pub display_name: String,
    pub description: String,
    pub price: u32,
    pub stock: Stock,
    #[serde(default)]
    pub mercantile_level_required: u32,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

/// Marketplace stock: the JSON holds either the string `"unlimited"` or a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Stock {
    Limited(u32),
    Unlimited(UnlimitedMarker),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnlimitedMarker {
    #[serde(rename = "unlimited")]
    Unlimited,
}

impl Stock {
    pub fn count(self) -> Option<u32> {
        match self {
            Stock::Limited(n) => Some(n),
            Stock::Unlimited(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CarnivalPrize {
    pub key: CarnivalPrizeId,
    pub display_name: String,
    pub description: String,
    pub ticket_cost: u32,
    /// `equipment`, `pet` or `xp_lamp`.
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub xp_amount: u64,
    #[serde(default)]
    pub requirements: KeyMap<SkillId, u32>,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoinRange {
    pub min: u32,
    pub max: u32,
}

/// A mercantile trade route (`trade_routes/*.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TradeRouteData {
    pub id: TradeRouteId,
    pub display_name: String,
    pub description: String,
    pub level_required: u32,
    pub coin_cost: u32,
    pub xp_ranges: KeyMap<u32, XpRange>,
    pub coin_ranges: KeyMap<u32, CoinRange>,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TownBuildingData {
    pub key: BuildingId,
    pub tiers: Vec<TownBuildingTierData>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TownBuildingTierData {
    pub construction_level_required: u32,
    pub coin_cost: u64,
    pub materials: KeyMap<ItemId, u32>,
    pub bonuses: KeyMap<Key, f64>,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

/// Rectangle on the house atlas, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HouseSpriteRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// One buildable house furnishing (`house_tiles.json` `items`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HouseTileDef {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    #[serde(default = "super::one")]
    pub footprint_w: u32,
    #[serde(default = "super::one")]
    pub footprint_h: u32,
    #[serde(default)]
    pub wall_mounted: bool,
    /// `center` (default), `left_edge` or `top_edge`.
    #[serde(default = "center")]
    pub anchor: String,
    /// Key of the rotated variant, when one exists.
    #[serde(default)]
    pub rotates_to: Option<HouseItemId>,
    /// Hidden from the palette (reached by rotating the partner piece).
    #[serde(default)]
    pub hidden: bool,
    /// Key whose display name this piece borrows.
    #[serde(default)]
    pub name_key: Option<HouseItemId>,
    /// Can only be placed on cells covered by a placed table.
    #[serde(default)]
    pub table_only: bool,
    #[serde(default = "furniture")]
    pub category: String,
    #[serde(default = "super::one")]
    pub level_required: u32,
    #[serde(default)]
    pub coin_cost: u64,
    #[serde(default)]
    pub materials: KeyMap<ItemId, u32>,
    #[serde(default)]
    pub xp: u64,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

fn center() -> String {
    "center".to_owned()
}

fn furniture() -> String {
    "furniture".to_owned()
}

/// Cost of an extra room or of one expansion cell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HouseCostTier {
    #[serde(default = "super::one")]
    pub level: u32,
    #[serde(default)]
    pub coins: u64,
    #[serde(default)]
    pub materials: KeyMap<ItemId, u32>,
    #[serde(default)]
    pub xp: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HouseTilesData {
    #[serde(default)]
    pub structural: KeyMap<Key, HouseSpriteRect>,
    /// Outdoor ground textures the player can select.
    #[serde(default)]
    pub grounds: KeyMap<Key, HouseSpriteRect>,
    #[serde(default)]
    pub items: KeyMap<HouseItemId, HouseTileDef>,
    /// `rooms[0]` is the cost of the second room (the starter room is free).
    #[serde(default)]
    pub rooms: Vec<HouseCostTier>,
    /// Per-new-cell expansion cost, indexed by room order (clamped to the last).
    #[serde(default)]
    pub expansion: Vec<HouseCostTier>,
}
