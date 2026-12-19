use crate::KeyMap;
use crate::{Requirement, Traits};

use serde::{Deserialize, Serialize};

use super::{
    BossId, DungeonId, EnemyId, GearModifier, ItemId, Key, MercenaryId, PetId, SeasonalEventId,
    SkillId, Tag, one_f32,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnemyData {
    pub name: EnemyId,
    pub display_name: String,
    pub hp: u32,
    pub combat_stats: EnemyCombatStats,
    pub defensive_stats: EnemyDefensiveStats,
    pub xp_drops: KeyMap<SkillId, u32>,
    #[serde(default)]
    pub drop_table: Vec<DropEntry>,
    #[serde(default)]
    pub always_drops: Vec<AlwaysDrop>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnemyCombatStats {
    pub attack_level: u32,
    pub strength_level: u32,
    pub defense_level: u32,
    pub attack_bonus: i32,
    pub strength_bonus: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnemyDefensiveStats {
    pub attack_defense: i32,
    pub strength_defense: i32,
    pub ranged_defense: i32,
    pub magic_defense: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DropEntry {
    pub item: ItemId,
    pub chance: f64,
    pub quantity_min: u32,
    pub quantity_max: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlwaysDrop {
    pub item: ItemId,
    pub quantity: u32,
}

/// A combat dungeon (`dungeons/*.json`), keyed by `name`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DungeonData {
    pub name: DungeonId,
    pub display_name: String,
    pub description: String,
    pub recommended_level: u32,
    pub enemy_spawns: Vec<EnemySpawn>,
    /// Only reachable through a lore unlock, not the level gate.
    #[serde(default)]
    pub lore_unlock_only: bool,
    /// Rolled once per completed run (not per kill).
    #[serde(default)]
    pub rare_drops: Vec<ChanceDrop>,
    /// The player cannot die here; HP is clamped to 1.
    #[serde(default)]
    pub safe_zone: bool,
    #[serde(default)]
    pub lore_hint: Option<String>,
    /// Only listed while the matching seasonal event is active.
    #[serde(default)]
    pub event_key: Option<SeasonalEventId>,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnemySpawn {
    pub enemy: EnemyId,
    pub weight: u32,
}

/// Item with a drop chance and no quantity range (dungeon/boss rare drops, skill drop tables).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChanceDrop {
    pub item: ItemId,
    pub chance: f64,
}

/// A boss or raid boss (`raid_bosses.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the flags of raid_bosses.json"
)]
pub struct BossData {
    pub id: BossId,
    pub display_name: String,
    pub emoji: String,
    pub description: String,
    pub combat_level_required: u32,
    pub duration_minutes: u32,
    pub hp: u32,
    pub combat_stats: BossCombatStats,
    pub defensive_stats: BossDefensiveStats,
    pub xp_rewards: KeyMap<SkillId, u32>,
    pub common_loot: BossCommonLoot,
    pub rare_drops: Vec<ChanceDrop>,
    #[serde(default)]
    pub pet: Option<BossPet>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub event_key: Option<SeasonalEventId>,
    /// Unlocked by completing the Grand Monument.
    #[serde(default)]
    pub requires_monument: bool,
    /// Unlocked once the town Dock is built.
    #[serde(default)]
    pub requires_dock: bool,
    /// Main story boss, listed once the story reaches its chapter.
    #[serde(default)]
    pub requires_story: bool,
    /// Minimum total level; 0 means no gate.
    #[serde(default)]
    pub total_level_required: u32,
    /// Raid tier: unbeatable solo, fought with hired mercenaries.
    #[serde(default)]
    pub raid: bool,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BossCombatStats {
    #[serde(default = "super::one")]
    pub attack_level: u32,
    #[serde(default = "super::one")]
    pub strength_level: u32,
    #[serde(default = "super::one")]
    pub defense_level: u32,
    #[serde(default)]
    pub attack_bonus: i32,
    #[serde(default)]
    pub strength_bonus: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BossDefensiveStats {
    #[serde(default)]
    pub attack_defense: i32,
    #[serde(default)]
    pub strength_defense: i32,
    #[serde(default)]
    pub ranged_defense: i32,
    #[serde(default)]
    pub magic_defense: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BossCommonLoot {
    pub coins_min: u32,
    pub coins_max: u32,
    pub items: KeyMap<ItemId, Range>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Range {
    pub min: u32,
    pub max: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BossPet {
    pub id: PetId,
    pub display_name: String,
    pub emoji: String,
    pub chance: f64,
}

/// The fighting style of a weapon item: the **closed** vocabulary of `equipment.json` `combat_style`. It names the
/// combat skill the weapon trains; melee is split in two (`attack` and `strength`), so a loadout can hold one weapon
/// per style. An unknown value is a load error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CombatStyle {
    Attack,
    Strength,
    Ranged,
    Magic,
}

impl CombatStyle {
    /// Every style.
    pub const ALL: [CombatStyle; 4] = [Self::Attack, Self::Strength, Self::Ranged, Self::Magic];

    /// The key used in content files (and Android).
    pub const fn key(self) -> &'static str {
        match self {
            Self::Attack => "attack",
            Self::Strength => "strength",
            Self::Ranged => "ranged",
            Self::Magic => "magic",
        }
    }
}

/// How a hireable mercenary fights (`mercenaries.json` `combat_style`): the **closed** vocabulary, where melee is one
/// style (unlike [`CombatStyle`], a mercenary has no separate attack and strength weapons).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MercenaryStyle {
    Melee,
    Ranged,
    Magic,
}

/// Where an item is worn or held: the **closed** vocabulary of `equipment.json` `slot`. It names the kind of
/// item, not a position in a player's loadout (a loadout has four weapon positions, one per combat style, but
/// every weapon item has the slot `weapon`; the combat style tells them apart).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EquipSlot {
    Weapon,
    Head,
    Body,
    Legs,
    Boots,
    Shield,
    Necklace,
    Ring,
    Cape,
    Signet,
    Pickaxe,
    Axe,
    FishingRod,
    Hoe,
    Hammer,
    Tinderbox,
    GrapplingHook,
    FryingPan,
    Lockpick,
}

impl EquipSlot {
    /// Every slot.
    pub const ALL: [EquipSlot; 19] = [
        Self::Weapon,
        Self::Head,
        Self::Body,
        Self::Legs,
        Self::Boots,
        Self::Shield,
        Self::Necklace,
        Self::Ring,
        Self::Cape,
        Self::Signet,
        Self::Pickaxe,
        Self::Axe,
        Self::FishingRod,
        Self::Hoe,
        Self::Hammer,
        Self::Tinderbox,
        Self::GrapplingHook,
        Self::FryingPan,
        Self::Lockpick,
    ];

    /// The key used in content files (and Android).
    pub const fn key(self) -> &'static str {
        match self {
            Self::Weapon => "weapon",
            Self::Head => "head",
            Self::Body => "body",
            Self::Legs => "legs",
            Self::Boots => "boots",
            Self::Shield => "shield",
            Self::Necklace => "necklace",
            Self::Ring => "ring",
            Self::Cape => "cape",
            Self::Signet => "signet",
            Self::Pickaxe => "pickaxe",
            Self::Axe => "axe",
            Self::FishingRod => "fishing_rod",
            Self::Hoe => "hoe",
            Self::Hammer => "hammer",
            Self::Tinderbox => "tinderbox",
            Self::GrapplingHook => "grappling_hook",
            Self::FryingPan => "frying_pan",
            Self::Lockpick => "lockpick",
        }
    }
}

/// Equipment, tools, capes and heirlooms (`equipment.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EquipmentData {
    pub name: ItemId,
    pub display_name: String,
    pub slot: EquipSlot,
    #[serde(default)]
    pub combat_style: Option<CombatStyle>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub attack_bonus: i32,
    #[serde(default)]
    pub strength_bonus: i32,
    #[serde(default)]
    pub defense_bonus: i32,
    #[serde(default)]
    pub ranged_attack_bonus: Option<i32>,
    #[serde(default)]
    pub ranged_strength_bonus: Option<i32>,
    #[serde(default)]
    pub magic_attack_bonus: Option<i32>,
    #[serde(default)]
    pub magic_damage_bonus: Option<i32>,
    #[serde(default)]
    pub requirements: KeyMap<SkillId, u32>,
    /// A rune the item supplies without limit, or `all`.
    #[serde(default, deserialize_with = "crate::id::read_rune_or_all")]
    pub infinite_runes: Option<String>,
    #[serde(default)]
    pub attack_speed: Option<f64>,
    // Gathering/skilling tool efficiency (absent for combat gear). Legacy inputs: folded into `modifiers`
    // at load and never written back.
    #[serde(default, skip_serializing)]
    pub mining_efficiency: Option<f32>,
    #[serde(default, skip_serializing)]
    pub woodcutting_efficiency: Option<f32>,
    #[serde(default, skip_serializing)]
    pub fishing_efficiency: Option<f32>,
    #[serde(default, skip_serializing)]
    pub farming_efficiency: Option<f32>,
    #[serde(default, skip_serializing)]
    pub smithing_efficiency: Option<f32>,
    #[serde(default, skip_serializing)]
    pub firemaking_efficiency: Option<f32>,
    #[serde(default, skip_serializing)]
    pub agility_efficiency: Option<f32>,
    #[serde(default, skip_serializing)]
    pub cooking_efficiency: Option<f32>,
    #[serde(default, skip_serializing)]
    pub thieving_efficiency: Option<f32>,
    #[serde(default)]
    pub cape_skill: Option<Key>,
    #[serde(default)]
    pub cape_bonus: f32,
    #[serde(default)]
    pub two_handed: bool,
    /// Marks an heirloom and names the skill whose XP levels it.
    #[serde(default)]
    pub heirloom_skill: Option<SkillId>,
    /// Item-level-1 stats; the plain fields hold the level-99 potential.
    #[serde(default)]
    pub heirloom_base: Option<HeirloomBase>,
    /// Gear boosts (ADR 0003). The legacy `*_efficiency` fields above are folded into this list at load.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<GearModifier>,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
    /// Behaviour tags; legacy fields are folded into them at load.
    #[serde(default, skip_serializing_if = "Traits::is_empty")]
    pub traits: Traits,
    /// Open, descriptive tags (ADR 0003): any string, authored by content and mods. Unlike the closed `traits`
    /// they bind no code behaviour; they are read by set selectors and queries.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<Tag>,
}

impl EquipmentData {
    /// Whether the item carries `tag`.
    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| t == tag)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeirloomBase {
    #[serde(default)]
    pub attack_bonus: i32,
    #[serde(default)]
    pub strength_bonus: i32,
    #[serde(default)]
    pub defense_bonus: i32,
    #[serde(default)]
    pub ranged_attack_bonus: i32,
    #[serde(default)]
    pub ranged_strength_bonus: i32,
    #[serde(default)]
    pub magic_attack_bonus: i32,
    #[serde(default)]
    pub magic_damage_bonus: i32,
    /// Starting value of whichever single `*_efficiency` field the tool defines.
    #[serde(default = "one_f32")]
    pub efficiency: f32,
}

impl Default for HeirloomBase {
    /// All stats 0, efficiency 1.0: what an item without `heirloom_base` starts from.
    fn default() -> Self {
        Self {
            attack_bonus: 0,
            strength_bonus: 0,
            defense_bonus: 0,
            ranged_attack_bonus: 0,
            ranged_strength_bonus: 0,
            magic_attack_bonus: 0,
            magic_damage_bonus: 0,
            efficiency: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellData {
    pub display_name: String,
    pub rune_type: ItemId,
    pub magic_level_required: u32,
    pub max_hit: u32,
    pub rune_cost: u32,
    #[serde(default)]
    pub description: String,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuneData {
    pub display_name: String,
    pub level_required: u32,
    pub essence_cost: u32,
    pub xp_per_rune: f64,
    pub time_per_rune: u32,
    #[serde(default)]
    pub description: String,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

/// A hireable raid mercenary (`mercenaries.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MercenaryData {
    pub id: MercenaryId,
    pub display_name: String,
    pub emoji: String,
    /// `cheap`, `seasoned` or `elite`: display grouping only.
    pub tier: String,
    pub combat_style: MercenaryStyle,
    pub attack_level: u32,
    pub strength_level: u32,
    pub defense_level: u32,
    pub hp: u32,
    pub attack_bonus: i32,
    pub strength_bonus: i32,
    /// Coins for a contract lasting until the next daily reset.
    pub hire_cost: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlayerTaskData {
    pub min_kills: u32,
    pub max_kills: u32,
    pub slayer_level: u32,
    pub xp_per_kill: u32,
}
