use crate::KeyMap;
use crate::Requirement;

use serde::{Deserialize, Serialize};

use super::{
    BlessingId, CreatureId, DungeonId, EnemySpawn, ItemId, Key, PetId, RecipeId, SkillId,
    SkillingDungeonId,
};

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
    pub key: BlessingId,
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
    pub id: PetId,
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
    pub creatures: KeyMap<CreatureId, ArenaCreature>,
    #[serde(default)]
    pub zones: Vec<ArenaZone>,
    /// In ladder order: each trainer awards the next badge.
    #[serde(default)]
    pub trainers: Vec<ArenaTrainer>,
    /// Treat item key to its effect.
    #[serde(default)]
    pub treats: KeyMap<ItemId, ArenaTreat>,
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
    pub pet_drop: PetId,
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
    pub id: CreatureId,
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
    pub creatures: Vec<CreatureId>,
    /// Rolled once per battle won.
    #[serde(default)]
    pub loot: Vec<ArenaLoot>,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArenaLoot {
    pub item: ItemId,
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
    pub team: Vec<CreatureId>,
    /// One-time reward for the first win.
    #[serde(default)]
    pub reward_coins: u64,
    #[serde(default)]
    pub reward_items: KeyMap<ItemId, u32>,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

/// What a prestige node grants. The set is **closed**: an unknown key in content is a load error, because
/// every effect needs engine support anyway. The 31 keys are those of Android's `PrestigeBoosts`
/// (`PrestigeBoosts.kt:23-53`); the value semantics are described in the prestige proposals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrestigeEffect {
    XpPct,
    YieldPct,
    FlowRate,
    FlowIntervalReduction,
    CombatStatFlat,
    SessionFloorMin,
    CapeScaling,
    BonusRollPct,
    CoinPct,
    CropRotationPct,
    CropRotationAlways,
    ToolEffPct,
    SuccessChancePct,
    ReclaimPct,
    HealPct,
    DeathKeepPct,
    QueueSlot,
    PetBoostPct,
    BlessingDurationPct,
    BlessingCostPct,
    PotionBonusFlat,
    InputSavePct,
    BuilderDiscountPct,
    SlayerPointsPct,
    SellPricePct,
    DoubleHitPct,
    SecondChance,
    ForetellSlots,
    SlayerMultiTask,
    UnlockRecipe,
    PerLevelBonus,
}

impl PrestigeEffect {
    /// Every effect, in the order of Android's constants.
    pub const ALL: [PrestigeEffect; 31] = [
        Self::XpPct,
        Self::YieldPct,
        Self::FlowRate,
        Self::FlowIntervalReduction,
        Self::CombatStatFlat,
        Self::SessionFloorMin,
        Self::CapeScaling,
        Self::BonusRollPct,
        Self::CoinPct,
        Self::CropRotationPct,
        Self::CropRotationAlways,
        Self::ToolEffPct,
        Self::SuccessChancePct,
        Self::ReclaimPct,
        Self::HealPct,
        Self::DeathKeepPct,
        Self::QueueSlot,
        Self::PetBoostPct,
        Self::BlessingDurationPct,
        Self::BlessingCostPct,
        Self::PotionBonusFlat,
        Self::InputSavePct,
        Self::BuilderDiscountPct,
        Self::SlayerPointsPct,
        Self::SellPricePct,
        Self::DoubleHitPct,
        Self::SecondChance,
        Self::ForetellSlots,
        Self::SlayerMultiTask,
        Self::UnlockRecipe,
        Self::PerLevelBonus,
    ];

    /// The key used in content files (and Android).
    pub const fn key(self) -> &'static str {
        match self {
            Self::XpPct => "xp_pct",
            Self::YieldPct => "yield_pct",
            Self::FlowRate => "flow_rate",
            Self::FlowIntervalReduction => "flow_interval_reduction",
            Self::CombatStatFlat => "combat_stat_flat",
            Self::SessionFloorMin => "session_floor_min",
            Self::CapeScaling => "cape_scaling",
            Self::BonusRollPct => "bonus_roll_pct",
            Self::CoinPct => "coin_pct",
            Self::CropRotationPct => "crop_rotation_pct",
            Self::CropRotationAlways => "crop_rotation_always",
            Self::ToolEffPct => "tool_eff_pct",
            Self::SuccessChancePct => "success_chance_pct",
            Self::ReclaimPct => "reclaim_pct",
            Self::HealPct => "heal_pct",
            Self::DeathKeepPct => "death_keep_pct",
            Self::QueueSlot => "queue_slot",
            Self::PetBoostPct => "pet_boost_pct",
            Self::BlessingDurationPct => "blessing_duration_pct",
            Self::BlessingCostPct => "blessing_cost_pct",
            Self::PotionBonusFlat => "potion_bonus_flat",
            Self::InputSavePct => "input_save_pct",
            Self::BuilderDiscountPct => "builder_discount_pct",
            Self::SlayerPointsPct => "slayer_points_pct",
            Self::SellPricePct => "sell_price_pct",
            Self::DoubleHitPct => "double_hit_pct",
            Self::SecondChance => "second_chance",
            Self::ForetellSlots => "foretell_slots",
            Self::SlayerMultiTask => "slayer_multi_task",
            Self::UnlockRecipe => "unlock_recipe",
            Self::PerLevelBonus => "per_level_bonus",
        }
    }
}

/// One purchasable node of a prestige skill tree.
///
/// `value` is the TOTAL granted at that node, not an increment (the engine takes the maximum purchased
/// value per path). `effect` is one of the closed [`PrestigeEffect`] set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrestigeNodeData {
    pub id: Key,
    pub cost: u32,
    pub effect: PrestigeEffect,
    #[serde(default)]
    pub value: f64,
    /// Lowercase race keys this node is locked to; absent means all races.
    #[serde(default)]
    pub races: Option<Vec<String>>,
    /// Recipe key unlocked (`unlock_recipe` effect only).
    #[serde(default)]
    pub unlock: Option<RecipeId>,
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
    pub skill: SkillId,
    pub paths: Vec<PrestigePathData>,
}

/// A skilling dungeon / expedition (`skilling_dungeons/*.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillingDungeonData {
    pub name: SkillingDungeonId,
    pub display_name: String,
    pub description: String,
    /// `mining`, `woodcutting` or `fishing`.
    pub skill: SkillId,
    pub level_required: u32,
    /// Combat dungeon that must be unlocked first; absent for tier-1 dungeons.
    #[serde(default)]
    pub requires_previous_unlock: Option<DungeonId>,
    pub xp_ranges: KeyMap<u32, super::XpRange>,
    pub drop_tables: KeyMap<u32, Vec<super::ChanceDrop>>,
    #[serde(default = "note_chance")]
    pub note_chance_per_frame: f64,
    #[serde(default = "note_threshold")]
    pub note_threshold: u32,
    /// Ordered lore texts, revealed one at a time as notes are found.
    pub note_texts: Vec<String>,
    /// Combat dungeon unlocked when `note_threshold` is reached.
    pub unlock_dungeon: DungeonId,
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

/// The Infinite Tower (`tower.json`, a single object). Tower-specific on purpose: a second endless mode would get
/// its own table. Floors use the fixed tier enemies up to `scaling.start_floor`; beyond it the last tier's enemies
/// keep scaling smoothly up to `scaling.end_floor`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TowerData {
    /// Chance per tick of meeting an enemy.
    pub encounter_rate: f64,
    pub recommended_level: TowerLevelRule,
    /// Ascending by `from_floor`; the first starts at floor 1. A floor uses the last tier with
    /// `from_floor <= floor`.
    pub tiers: Vec<TowerTier>,
    pub scaling: TowerScalingData,
}

/// `recommended_level = min(floor * per_floor, cap)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TowerLevelRule {
    pub per_floor: u32,
    pub cap: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TowerTier {
    pub from_floor: u32,
    pub enemy_spawns: Vec<EnemySpawn>,
}

/// Floor scaling of the enemies beyond `start_floor`. The multipliers are stored as the *extra* over 1.0
/// (`hp_mult = 1 + progress * hp_extra`) so that Android's `f32` operation order is reproduced exactly.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TowerScalingData {
    /// No scaling up to and including this floor.
    pub start_floor: u32,
    /// Full scaling from this floor on.
    pub end_floor: u32,
    /// Extra hit points at full scaling (9.0 is x10).
    pub hp_extra: f32,
    /// Extra attack and defence at full scaling (0.3 is +30%).
    pub stat_extra: f32,
}
