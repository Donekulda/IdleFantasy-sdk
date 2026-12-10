use crate::KeyMap;

use serde::{Deserialize, Serialize};

use super::{BossId, DungeonId, ItemId, Key, PetId, SeasonalEventId, SkillId, emoji_fire};

/// A yearly seasonal event template (`seasonal_events.json`). `id` is the series key; the calendar
/// (engine side) stamps out each year's dated run, so the runtime-only fields of Android are not here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeasonalEventData {
    pub id: SeasonalEventId,
    pub display_name: String,
    /// `spring`, `summer`, `autumn` or `winter` (meteorological, UTC).
    pub season: String,
    /// First year this event runs.
    #[serde(default = "first_year")]
    pub first_year: u32,
    pub token_goal: u32,
    /// Subset of `bounty`, `expedition`, `boss`, `minigame`.
    pub pillars: Vec<String>,
    #[serde(default = "icon")]
    pub icon_emoji: String,
    #[serde(default)]
    pub bounty_tasks: Vec<SeasonalBountyTaskData>,
    /// How long a Bounty Board slot waits after a claim before a new task rotates in.
    #[serde(default = "hour_ms")]
    pub bounty_rotation_ms: u64,
    #[serde(default)]
    pub expedition_dungeon_key: Option<DungeonId>,
    /// Multi-dungeon events list every expedition here.
    #[serde(default)]
    pub expedition_dungeon_keys: Vec<DungeonId>,
    #[serde(default)]
    pub boss_key: Option<BossId>,
    #[serde(default)]
    pub minigame: Option<SeasonalMinigameConfig>,
    #[serde(default)]
    pub reward_tiers: Vec<SeasonalRewardTierData>,
    /// Coin-priced offers of the event's Night Market; empty means no market.
    #[serde(default)]
    pub night_market: Vec<NightMarketOfferData>,
    /// English fallback for the earned banner; `%1$d` is replaced with the run's year.
    pub banner_text: String,
    #[serde(default)]
    pub banner_icon: Option<String>,
}

impl SeasonalEventData {
    /// Every expedition dungeon key, whichever field the JSON used.
    pub fn expedition_keys(&self) -> Vec<&DungeonId> {
        if self.expedition_dungeon_keys.is_empty() {
            self.expedition_dungeon_key.iter().collect()
        } else {
            self.expedition_dungeon_keys.iter().collect()
        }
    }
}

fn first_year() -> u32 {
    2026
}

fn icon() -> String {
    "🎯".to_owned()
}

fn hour_ms() -> u64 {
    3_600_000
}

/// A Bounty Board task; `type` is `gather`, `craft`, `kill` or `turn_in`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeasonalBountyTaskData {
    pub id: Key,
    #[serde(rename = "type")]
    pub kind: String,
    pub target: Key,
    pub amount: u32,
    pub display_name: String,
    pub hint: String,
    /// Skill the task is done in; absent for `kill` tasks, which route via the expedition dungeon.
    #[serde(default)]
    pub skill: Option<SkillId>,
}

/// A seasonal minigame; `type` is `whack` (default) or `sequence`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeasonalMinigameConfig {
    pub id: Key,
    pub display_name: String,
    pub rounds: u32,
    pub hole_count: u32,
    pub hits_required: u32,
    pub visible_ms: u64,
    pub cooldown_ms: u64,
    /// Easy mode timing; defaults to the normal values.
    #[serde(default)]
    pub visible_ms_easy: Option<u64>,
    #[serde(default)]
    pub cooldown_ms_easy: Option<u64>,
    #[serde(default = "emoji_fire")]
    pub emoji: String,
    #[serde(default = "whack", rename = "type")]
    pub kind: String,
}

impl SeasonalMinigameConfig {
    pub fn visible_ms_easy(&self) -> u64 {
        self.visible_ms_easy.unwrap_or(self.visible_ms)
    }

    pub fn cooldown_ms_easy(&self) -> u64 {
        self.cooldown_ms_easy.unwrap_or(self.cooldown_ms)
    }
}

fn whack() -> String {
    "whack".to_owned()
}

/// One reward tier on the token track; all payload fields are optional.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeasonalRewardTierData {
    pub tokens: u32,
    pub description: String,
    #[serde(default)]
    pub coins: u64,
    #[serde(default)]
    pub items: KeyMap<ItemId, u32>,
    #[serde(default)]
    pub pet_id: Option<PetId>,
    /// Grants the 48h XP boost for free.
    #[serde(default)]
    pub xp_boost: bool,
}

/// A coin-priced Night Market offer: an item bundle or a utility `effect`
/// (`skip_bounty_cooldowns`, `skip_minigame_cooldown`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NightMarketOfferData {
    pub id: Key,
    pub display_name: String,
    pub coin_cost: u64,
    /// Purchase cap per event; absent means repeatable.
    #[serde(default)]
    pub limit: Option<u32>,
    #[serde(default)]
    pub items: KeyMap<ItemId, u32>,
    #[serde(default)]
    pub effect: Option<String>,
}
