use crate::KeyMap;
use crate::{Requirement, Traits};

use serde::{Deserialize, Serialize};

use super::{AgilityCourseId, ChanceDrop, ItemId, Key, SkillId, ThievingNpcId, max_level, one};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct XpRange {
    pub min: u32,
    pub max: u32,
}

/// A skill (`skills/*.json`). Android splits these into `SkillData` and `GatheringSkillData`; the SDK keeps
/// one type whose `gathering` part is present when the file has `xp_ranges` or `drop_tables`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "SkillFile", into = "SkillFile")]
pub struct SkillData {
    pub name: SkillId,
    pub display_name: String,
    pub description: String,
    pub max_level: u32,
    pub gathering: Option<GatheringData>,
}

/// XP ranges and drop tables of a gathering skill, each keyed by minimum level threshold.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GatheringData {
    pub xp_ranges: KeyMap<u32, XpRange>,
    pub drop_tables: KeyMap<u32, Vec<ChanceDrop>>,
}

/// On-disk shape of a skill file.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct SkillFile {
    name: SkillId,
    display_name: String,
    description: String,
    #[serde(default = "max_level")]
    max_level: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    xp_ranges: Option<KeyMap<u32, XpRange>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    drop_tables: Option<KeyMap<u32, Vec<ChanceDrop>>>,
}

impl From<SkillFile> for SkillData {
    fn from(f: SkillFile) -> Self {
        let gathering = (f.xp_ranges.is_some() || f.drop_tables.is_some()).then(|| GatheringData {
            xp_ranges: f.xp_ranges.unwrap_or_default(),
            drop_tables: f.drop_tables.unwrap_or_default(),
        });
        Self {
            name: f.name,
            display_name: f.display_name,
            description: f.description,
            max_level: f.max_level,
            gathering,
        }
    }
}

impl From<SkillData> for SkillFile {
    fn from(s: SkillData) -> Self {
        let (xp_ranges, drop_tables) = match s.gathering {
            Some(g) => (Some(g.xp_ranges), Some(g.drop_tables)),
            None => (None, None),
        };
        Self {
            name: s.name,
            display_name: s.display_name,
            description: s.description,
            max_level: s.max_level,
            xp_ranges,
            drop_tables,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OreData {
    pub display_name: String,
    pub level_required: u32,
    pub xp_per_ore: u32,
    pub time_per_ore: u32,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TreeData {
    pub display_name: String,
    pub log_name: ItemId,
    pub log_display_name: String,
    pub level_required: u32,
    pub xp_per_log: u32,
    pub time_per_log: u32,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

/// Bonus gem drop while mining (`gems.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GemData {
    pub display_name: String,
    pub description: String,
    pub drop_rate: f64,
    pub rarity: String,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FishData {
    pub display_name: String,
    pub level_required: u32,
    pub xp_per_catch: u32,
    pub time_per_catch: u32,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

/// A burnable log (`logs.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogData {
    pub display_name: String,
    pub level_required: u32,
    pub xp_per_log: u32,
    #[serde(default = "one")]
    pub time_per_log: u32,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgilityCourseData {
    pub name: AgilityCourseId,
    pub display_name: String,
    pub level_required: u32,
    pub xp_per_success: u32,
    #[serde(default)]
    pub description: String,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoneData {
    pub name: ItemId,
    pub display_name: String,
    pub description: String,
    pub xp_per_bone: f64,
    #[serde(default = "sixty")]
    pub time_per_bone: u32,
    #[serde(default)]
    pub is_ash: bool,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

fn sixty() -> u32 {
    60
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThievingLootEntry {
    pub item: ItemId,
    pub chance: f64,
    #[serde(default = "one")]
    pub min_qty: u32,
    #[serde(default = "one")]
    pub max_qty: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThievingNpcData {
    pub key: ThievingNpcId,
    pub display_name: String,
    pub level_required: u32,
    pub base_xp: u32,
    pub coins_min: u32,
    pub coins_max: u32,
    #[serde(default)]
    pub loot_table: Vec<ThievingLootEntry>,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CropData {
    pub id: ItemId,
    pub display_name: String,
    pub emoji: String,
    pub seed_name: ItemId,
    pub growth_time_hours: u32,
    pub farming_level_required: u32,
    pub planting_xp: u32,
    pub harvest_xp: u32,
    pub yield_min: u32,
    pub yield_max: u32,
    #[serde(default)]
    pub seed_cost: u32,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

impl CropData {
    /// Growth time in milliseconds.
    pub fn growth_time_ms(&self) -> u64 {
        u64::from(self.growth_time_hours) * 3_600_000
    }
}

/// Smithing recipe (`recipes/smithing.json`): smelting bars or forging items.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SmithingRecipe {
    #[serde(rename = "type")]
    pub kind: String,
    pub display_name: String,
    pub level_required: u32,
    pub materials: KeyMap<ItemId, u32>,
    pub output_quantity: u32,
    pub xp_per_item: f64,
    pub time_per_item: u32,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

/// Cooking recipe (`recipes/cooking.json`): raw to cooked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CookingRecipe {
    pub raw_item: ItemId,
    pub cooked_item: ItemId,
    pub display_name: String,
    pub level_required: u32,
    pub xp_per_item: f64,
    pub healing_value: u32,
    pub time_per_item: u32,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
    /// Behaviour tags; legacy fields are folded into them at load.
    #[serde(default, skip_serializing_if = "Traits::is_empty")]
    pub traits: Traits,
}

/// Fletching recipe (`recipes/fletching.json`): bows, arrows and components.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FletchingRecipe {
    pub item_name: ItemId,
    pub display_name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub level_required: u32,
    pub xp_per_item: f64,
    pub materials: KeyMap<ItemId, u32>,
    pub output_quantity: u32,
    pub time_per_batch: u32,
    #[serde(default)]
    pub damage: Option<i32>,
    #[serde(default)]
    pub attack_bonus: Option<i32>,
    #[serde(default)]
    pub strength_bonus: Option<i32>,
    #[serde(default)]
    pub requirements: KeyMap<SkillId, u32>,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

/// Crafting recipe (`recipes/crafting.json`): jewellery and other precious items.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CraftingRecipe {
    #[serde(rename = "type")]
    pub kind: String,
    pub display_name: String,
    pub level_required: u32,
    pub materials: KeyMap<ItemId, u32>,
    pub output_quantity: u32,
    pub xp_per_item: f64,
    pub time_per_item: u32,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

/// Construction recipe (`recipes/construction.json`): furniture and structures.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConstructionRecipe {
    pub display_name: String,
    pub level_required: u32,
    pub materials: KeyMap<ItemId, u32>,
    pub output_quantity: u32,
    pub xp_per_item: f64,
    pub time_per_item: u32,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

/// Herblore recipe (`recipes/herblore.json`): a potion and the stat bonuses it grants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HerbloreRecipe {
    pub display_name: String,
    pub level_required: u32,
    pub materials: KeyMap<ItemId, u32>,
    #[serde(default = "one")]
    pub output_quantity: u32,
    pub xp_per_item: f64,
    #[serde(default = "onetwenty")]
    pub time_per_item: u32,
    pub effects: KeyMap<Key, u32>,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

fn onetwenty() -> u32 {
    120
}
