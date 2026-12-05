use crate::KeyMap;

use serde::de::DeserializeOwned;

use crate::error::{ContentError, ValidationReport};
use crate::schema::*;
use crate::source::ContentSource;

/// The whole static game data set, typed. Immutable after loading.
///
/// Tables are keyed by the object's key (`BTreeMap`, so iteration order is deterministic). Directory
/// families (`dungeons/`, `skills/`, ...) are keyed by the `name` inside each file, like Android does.
#[derive(Debug, Clone, PartialEq)]
pub struct Content {
    /// `items.json`: item categories (`ores`, `bars`, `weapons`, ...) and their item keys.
    pub item_categories: KeyMap<String, Vec<Key>>,
    pub skills: KeyMap<Key, SkillData>,
    pub ores: KeyMap<Key, OreData>,
    pub trees: KeyMap<Key, TreeData>,
    pub gems: KeyMap<Key, GemData>,
    pub fish: KeyMap<Key, FishData>,
    pub logs: KeyMap<Key, LogData>,
    pub agility_courses: KeyMap<Key, AgilityCourseData>,
    pub bones: KeyMap<Key, BoneData>,
    pub runes: KeyMap<Key, RuneData>,
    pub spells: KeyMap<Key, SpellData>,
    pub crops: KeyMap<Key, CropData>,
    pub thieving_npcs: KeyMap<Key, ThievingNpcData>,
    pub enemies: KeyMap<Key, EnemyData>,
    pub dungeons: KeyMap<Key, DungeonData>,
    pub skilling_dungeons: KeyMap<Key, SkillingDungeonData>,
    /// `raid_bosses.json`: bosses and raid bosses.
    pub bosses: KeyMap<Key, BossData>,
    pub mercenaries: Vec<MercenaryData>,
    pub equipment: KeyMap<Key, EquipmentData>,
    pub blessings: Vec<BlessingData>,
    pub slayer_tasks: KeyMap<Key, SlayerTaskData>,
    pub smithing_recipes: KeyMap<Key, SmithingRecipe>,
    pub cooking_recipes: KeyMap<Key, CookingRecipe>,
    pub fletching_recipes: KeyMap<Key, FletchingRecipe>,
    pub crafting_recipes: KeyMap<Key, CraftingRecipe>,
    pub herblore_recipes: KeyMap<Key, HerbloreRecipe>,
    pub construction_recipes: KeyMap<Key, ConstructionRecipe>,
    pub quests: KeyMap<Key, QuestData>,
    pub daily_quests: Vec<DailyQuestTemplate>,
    pub weekly_quests: Vec<WeeklyQuestTemplate>,
    pub guild_quests: KeyMap<Key, GuildQuestData>,
    pub guild_daily_quests: Vec<GuildDailyTemplate>,
    pub seasonal_events: KeyMap<Key, SeasonalEventData>,
    pub pets: KeyMap<Key, PetData>,
    pub pet_arena: PetArenaData,
    pub marketplace: KeyMap<Key, MarketplaceCategory>,
    pub carnival_prizes: KeyMap<Key, CarnivalPrize>,
    pub town_buildings: KeyMap<Key, TownBuildingData>,
    pub house_tiles: HouseTilesData,
    /// Trade routes sorted by `level_required`.
    pub trade_routes: Vec<TradeRouteData>,
    /// Prestige trees keyed by skill.
    pub prestige_trees: KeyMap<Key, PrestigeSkillTreeData>,
}

impl Content {
    /// The content shipped with this crate (the `sdk/content` directory, embedded at build time).
    #[cfg(feature = "embedded-content")]
    pub fn embedded() -> Result<Self, ContentError> {
        Self::from_source(&crate::source::EmbeddedContent)
    }

    /// Loads content from a directory with the same layout as `sdk/content` (mods, tests).
    #[cfg(feature = "fs")]
    pub fn from_dir(path: impl Into<std::path::PathBuf>) -> Result<Self, ContentError> {
        Self::from_source(&crate::source::DirSource::new(path))
    }

    /// Checks every cross reference (spawns to enemies, recipe inputs to items, quest targets, ...).
    /// Every issue names file and key.
    pub fn validate(&self) -> ValidationReport {
        crate::validate::run(self)
    }

    /// Loads content from any source (Android assets, memory, a download, ...).
    pub fn from_source(src: &dyn ContentSource) -> Result<Self, ContentError> {
        Ok(Self {
            item_categories: file(src, "items.json")?,
            skills: family(src, "skills", |s: &SkillData| s.name.clone())?,
            ores: file(src, "ores.json")?,
            trees: file(src, "trees.json")?,
            gems: file(src, "gems.json")?,
            fish: file(src, "fish.json")?,
            logs: file(src, "logs.json")?,
            agility_courses: file(src, "agility_courses.json")?,
            bones: file(src, "bones.json")?,
            runes: file(src, "runes.json")?,
            spells: file(src, "spells.json")?,
            crops: file(src, "crops.json")?,
            thieving_npcs: keyed(src, "thieving_npcs.json", |n: &ThievingNpcData| {
                n.key.clone()
            })?,
            enemies: file(src, "enemies.json")?,
            dungeons: family(src, "dungeons", |d: &DungeonData| d.name.clone())?,
            skilling_dungeons: family(src, "skilling_dungeons", |d: &SkillingDungeonData| {
                d.name.clone()
            })?,
            bosses: file(src, "raid_bosses.json")?,
            mercenaries: file(src, "mercenaries.json")?,
            equipment: file(src, "equipment.json")?,
            blessings: file(src, "blessings.json")?,
            slayer_tasks: file(src, "slayer_tasks.json")?,
            smithing_recipes: file(src, "recipes/smithing.json")?,
            cooking_recipes: file(src, "recipes/cooking.json")?,
            fletching_recipes: file(src, "recipes/fletching.json")?,
            crafting_recipes: file(src, "recipes/crafting.json")?,
            herblore_recipes: file(src, "recipes/herblore.json")?,
            construction_recipes: file(src, "recipes/construction.json")?,
            quests: file(src, "quests.json")?,
            daily_quests: file(src, "daily_quests.json")?,
            weekly_quests: file(src, "weekly_quests.json")?,
            guild_quests: file(src, "guild_quests.json")?,
            guild_daily_quests: file(src, "guild_daily_quests.json")?,
            seasonal_events: file(src, "seasonal_events.json")?,
            pets: file(src, "pets.json")?,
            pet_arena: file(src, "pet_arena.json")?,
            marketplace: file(src, "marketplace.json")?,
            carnival_prizes: file(src, "carnival_prizes.json")?,
            town_buildings: file(src, "buildings.json")?,
            house_tiles: file(src, "house_tiles.json")?,
            trade_routes: trade_routes(src)?,
            prestige_trees: keyed(src, "prestige_paths.json", |t: &PrestigeSkillTreeData| {
                t.skill.clone()
            })?,
        })
    }
}

fn file<T: DeserializeOwned>(src: &dyn ContentSource, path: &str) -> Result<T, ContentError> {
    let text = src.read(path)?;
    serde_json::from_str(&text).map_err(|source| ContentError::Parse {
        path: path.to_owned(),
        source,
    })
}

/// A JSON array turned into a map by `key`.
fn keyed<T: DeserializeOwned>(
    src: &dyn ContentSource,
    path: &str,
    key: impl Fn(&T) -> Key,
) -> Result<KeyMap<Key, T>, ContentError> {
    let list: Vec<T> = file(src, path)?;
    let mut map = KeyMap::new();
    for item in list {
        let k = key(&item);
        if map.insert(k.clone(), item).is_some() {
            return Err(ContentError::DuplicateKey {
                path: path.to_owned(),
                key: k,
            });
        }
    }
    Ok(map)
}

/// A directory of one-object files turned into a map by `key`.
fn family<T: DeserializeOwned>(
    src: &dyn ContentSource,
    dir: &str,
    key: impl Fn(&T) -> Key,
) -> Result<KeyMap<Key, T>, ContentError> {
    let mut map = KeyMap::new();
    for name in src.list(dir)? {
        let path = format!("{dir}/{name}");
        let item: T = file(src, &path)?;
        let k = key(&item);
        if map.insert(k.clone(), item).is_some() {
            return Err(ContentError::DuplicateKey { path, key: k });
        }
    }
    Ok(map)
}

fn trade_routes(src: &dyn ContentSource) -> Result<Vec<TradeRouteData>, ContentError> {
    let mut routes: Vec<TradeRouteData> =
        family(src, "trade_routes", |r: &TradeRouteData| r.id.clone())?
            .into_inner()
            .into_values()
            .collect();
    routes.sort_by_key(|r| r.level_required);
    Ok(routes)
}
