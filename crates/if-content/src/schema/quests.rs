use crate::KeyMap;
use crate::Requirement;

use serde::{Deserialize, Serialize};

use super::{
    DungeonId, GuildDailyQuestId, GuildId, GuildQuestId, ItemId, Key, QuestId, QuestTemplateId,
    SkillId, one,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuestData {
    pub id: QuestId,
    pub name: String,
    pub skill: SkillId,
    pub tier: u32,
    #[serde(default)]
    pub requires_previous: Option<QuestId>,
    #[serde(rename = "type")]
    pub kind: String,
    pub target: Key,
    pub amount: u32,
    pub description: String,
    pub rewards: QuestRewards,
    /// Hidden until this combat dungeon is unlocked.
    #[serde(default)]
    pub requires_dungeon_unlock: Option<DungeonId>,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuestRewards {
    #[serde(default)]
    pub coins: u32,
    #[serde(default)]
    pub xp: u32,
    #[serde(default)]
    pub items: KeyMap<ItemId, u32>,
}

/// A daily quest template (`daily_quests.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DailyQuestTemplate {
    pub id: QuestTemplateId,
    pub display_name: String,
    pub skill: SkillId,
    #[serde(rename = "type")]
    pub kind: String,
    pub target: Key,
    pub amount: u32,
    pub description: String,
    #[serde(default = "one")]
    pub level_required: u32,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

/// A weekly quest template (`weekly_quests.json`); same shape as the daily one.
pub type WeeklyQuestTemplate = DailyQuestTemplate;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GuildQuestRewards {
    #[serde(default)]
    pub coins: u32,
    #[serde(default)]
    pub xp: u32,
    #[serde(default)]
    pub xp_skill: String,
    #[serde(default)]
    pub items: KeyMap<ItemId, u32>,
    #[serde(default)]
    pub reputation: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GuildQuestData {
    pub id: GuildQuestId,
    pub guild: GuildId,
    pub guild_level_required: u32,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub target: Key,
    pub amount: u32,
    pub description: String,
    pub rewards: GuildQuestRewards,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GuildDailyTemplate {
    pub id: GuildDailyQuestId,
    pub guild: GuildId,
    pub guild_level_min: u32,
    pub guild_level_max: u32,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub target: Key,
    pub amount: u32,
    pub description: String,
    pub rewards: GuildQuestRewards,
    /// Gate of this entry (ADR 0002); legacy gate fields are folded into it at load.
    #[serde(default, skip_serializing_if = "Requirement::is_always")]
    pub requires: Requirement,
}
