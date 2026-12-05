use crate::KeyMap;
use crate::Requirement;

use serde::{Deserialize, Serialize};

use super::Key;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum BlessingType {
    Xp,
    Defense,
    Coins,
}

/// A church blessing (`blessings.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlessingData {
    pub key: Key,
    pub prayer_level_required: u32,
    #[serde(rename = "type")]
    pub kind: BlessingType,
    /// 1.10 multiplier for XP, 3 for defense, 0.10 for coins.
    pub magnitude: f32,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PetData {
    pub id: Key,
    pub display_name: String,
    pub emoji: String,
    pub description: String,
    pub source: String,
    pub effect_type: String,
    pub boosted_skill: String,
    pub boost_percent: u32,
    /// `melee`, `ranged` or `magic`; each beats the next.
    #[serde(default = "melee")]
    pub battle_type: String,
    /// `common` to `legendary`.
    #[serde(default = "common")]
    pub rarity: String,
    #[serde(default = "sixty_four")]
    pub base_attack: u32,
    #[serde(default = "sixty_four")]
    pub base_defense: u32,
    #[serde(default = "sixty_four")]
    pub base_hp: u32,
}

fn melee() -> String {
    "melee".to_owned()
}

fn common() -> String {
    "common".to_owned()
}

fn sixty_four() -> u32 {
    64
}

/// Pet Arena content (`pet_arena.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PetArenaData {
    #[serde(default)]
    pub creatures: KeyMap<Key, ArenaCreature>,
    #[serde(default)]
    pub zones: Vec<ArenaZone>,
    /// In ladder order: each trainer awards the next badge.
    #[serde(default)]
    pub trainers: Vec<ArenaTrainer>,
    /// Treat item key to its effect.
    #[serde(default)]
    pub treats: KeyMap<Key, ArenaTreat>,
    /// One enormous foe against an 8-pet team, after all 8 badges.
    #[serde(default)]
    pub ultimate: Option<ArenaUltimate>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArenaUltimate {
    pub id: Key,
    pub emoji: String,
    pub level: u32,
    pub attack: u32,
    pub defense: u32,
    pub max_hp: u32,
    /// Its type cycles through these, one phase at a time.
    pub phases: Vec<String>,
    pub phase_turns: u32,
    pub attacks_per_turn: u32,
    /// Every this many turns it also strikes the whole team for `area_factor` of a normal hit.
    pub area_every: u32,
    pub area_factor: f64,
    /// From this turn on its damage is multiplied by `enrage_multiplier`.
    pub enrage_turn: u32,
    pub enrage_multiplier: f64,
    #[serde(default = "eight")]
    pub team_size: u32,
    pub pet_drop: Key,
    pub pet_chance: f64,
    #[serde(default)]
    pub xp_each: u64,
    /// Rolled on every win, on top of the pet chance.
    #[serde(default)]
    pub loot: Vec<ArenaLoot>,
}

fn eight() -> u32 {
    8
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArenaTreat {
    /// Share of the pet's max HP restored per treat.
    pub heal: f64,
    /// Attack and defense bonus (%) for the pet's next battle session.
    pub well_fed: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArenaCreature {
    pub id: Key,
    pub emoji: String,
    pub battle_type: String,
    pub base_attack: u32,
    pub base_defense: u32,
    pub base_hp: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArenaZone {
    pub id: Key,
    pub emoji: String,
    pub level_min: u32,
    pub level_max: u32,
    #[serde(default)]
    pub badges_required: u32,
    /// Wild creature strength; absent means the pet-battle default.
    #[serde(default)]
    pub strength: Option<f64>,
    pub creatures: Vec<Key>,
    /// Rolled once per battle won.
    #[serde(default)]
    pub loot: Vec<ArenaLoot>,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArenaLoot {
    pub item: Key,
    pub chance: f64,
    #[serde(default = "super::one")]
    pub quantity_min: u32,
    #[serde(default = "super::one")]
    pub quantity_max: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArenaTrainer {
    pub id: Key,
    pub emoji: String,
    pub badge_emoji: String,
    /// Every creature on the team fights at this level.
    pub level: u32,
    pub team: Vec<Key>,
    /// One-time reward for the first win.
    #[serde(default)]
    pub reward_coins: u64,
    #[serde(default)]
    pub reward_items: KeyMap<Key, u32>,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

/// One purchasable node of a prestige skill tree.
///
/// `value` is the TOTAL granted at that node, not an increment (the engine takes the maximum purchased
/// value per path). `effect` is one of `xp_pct`, `yield_pct`, `flow_rate`, `flow_interval_reduction`,
/// `combat_stat_flat`, `session_floor_min`, `cape_scaling`, `bonus_roll_pct`, `coin_pct`,
/// `crop_rotation_pct`, `crop_rotation_always`, `double_hit_pct`, `second_chance`, `foretell_slots`,
/// `slayer_multi_task`, `unlock_recipe`, `per_level_bonus`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrestigeNodeData {
    pub id: Key,
    pub cost: u32,
    pub effect: String,
    #[serde(default)]
    pub value: f64,
    /// Lowercase race keys this node is locked to; absent means all races.
    #[serde(default)]
    pub races: Option<Vec<String>>,
    /// Recipe key unlocked (`unlock_recipe` effect only).
    #[serde(default)]
    pub unlock: Option<Key>,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

/// An ordered tier chain: each node requires the previous node in the same path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrestigePathData {
    pub key: Key,
    /// Auto paths aren't bought with points: tier N is earned by the skill's Nth prestige.
    #[serde(default)]
    pub auto: bool,
    pub nodes: Vec<PrestigeNodeData>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrestigeSkillTreeData {
    pub skill: Key,
    pub paths: Vec<PrestigePathData>,
}

/// A skilling dungeon / expedition (`skilling_dungeons/*.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillingDungeonData {
    pub name: Key,
    pub display_name: String,
    pub description: String,
    /// `mining`, `woodcutting` or `fishing`.
    pub skill: Key,
    pub level_required: u32,
    /// Combat dungeon that must be unlocked first; absent for tier-1 dungeons.
    #[serde(default)]
    pub requires_previous_unlock: Option<Key>,
    pub xp_ranges: KeyMap<u32, super::XpRange>,
    pub drop_tables: KeyMap<u32, Vec<super::ChanceDrop>>,
    #[serde(default = "note_chance")]
    pub note_chance_per_frame: f64,
    #[serde(default = "note_threshold")]
    pub note_threshold: u32,
    /// Ordered lore texts, revealed one at a time as notes are found.
    pub note_texts: Vec<String>,
    /// Combat dungeon unlocked when `note_threshold` is reached.
    pub unlock_dungeon: Key,
    pub unlock_message: String,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

fn note_chance() -> f64 {
    0.015
}

fn note_threshold() -> u32 {
    5
}
