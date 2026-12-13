//! [`Table`]: every content table, with the file (or folder) it is read from. The single source of truth for
//! recognised file names, provenance keys and references to entries of another table.

/// One content table. [`Table::name`] is the `snake_case` name of the matching [`Content`](crate::Content) field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Table {
    ItemCategories,
    Skills,
    Ores,
    Trees,
    Gems,
    Fish,
    Logs,
    AgilityCourses,
    Bones,
    Runes,
    Spells,
    Crops,
    ThievingNpcs,
    Enemies,
    Dungeons,
    SkillingDungeons,
    Bosses,
    Mercenaries,
    Equipment,
    EquipmentSets,
    Blessings,
    SlayerTasks,
    SmithingRecipes,
    CookingRecipes,
    FletchingRecipes,
    CraftingRecipes,
    HerbloreRecipes,
    ConstructionRecipes,
    Quests,
    DailyQuests,
    WeeklyQuests,
    GuildQuests,
    GuildDailyQuests,
    SeasonalEvents,
    Pets,
    PetArena,
    Marketplace,
    CarnivalPrizes,
    TownBuildings,
    HouseTiles,
    Tower,
    TradeRoutes,
    PrestigeTrees,
    Variables,
    Curves,
    Spheres,
    Effects,
}

/// How the entries of a table are read. Every table except the defines is the folder `data/<ns>/<table>/`
/// whose `.json` files are objects `id -> entry` (ADR 0011).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Storage {
    /// Entries keyed by id.
    Map,
    /// Entries keyed by id that also carry the id in a field (checked to match).
    Keyed,
    /// Entries keyed by id, kept as a list sorted by their `order` field, ties by id.
    Ordered,
    /// A section of `data/<ns>/defines/` (single objects, variables, curves).
    Define,
}

/// The folder of every pack that holds rule data: `data/<ns>/<table>/<file>.json`.
pub const DATA_DIR: &str = "data";
/// The data folder of singletons and constants (`data/<ns>/defines/*.json`).
pub const DEFINES_DIR: &str = "defines";

impl Table {
    pub const ALL: [Table; 47] = [
        Self::ItemCategories,
        Self::Skills,
        Self::Ores,
        Self::Trees,
        Self::Gems,
        Self::Fish,
        Self::Logs,
        Self::AgilityCourses,
        Self::Bones,
        Self::Runes,
        Self::Spells,
        Self::Crops,
        Self::ThievingNpcs,
        Self::Enemies,
        Self::Dungeons,
        Self::SkillingDungeons,
        Self::Bosses,
        Self::Mercenaries,
        Self::Equipment,
        Self::EquipmentSets,
        Self::Blessings,
        Self::SlayerTasks,
        Self::SmithingRecipes,
        Self::CookingRecipes,
        Self::FletchingRecipes,
        Self::CraftingRecipes,
        Self::HerbloreRecipes,
        Self::ConstructionRecipes,
        Self::Quests,
        Self::DailyQuests,
        Self::WeeklyQuests,
        Self::GuildQuests,
        Self::GuildDailyQuests,
        Self::SeasonalEvents,
        Self::Pets,
        Self::PetArena,
        Self::Marketplace,
        Self::CarnivalPrizes,
        Self::TownBuildings,
        Self::HouseTiles,
        Self::Tower,
        Self::TradeRoutes,
        Self::PrestigeTrees,
        Self::Variables,
        Self::Curves,
        Self::Spheres,
        Self::Effects,
    ];

    /// The `snake_case` name, equal to the [`Content`](crate::Content) field (`"quests"`, `"town_buildings"`).
    pub fn name(self) -> &'static str {
        match self {
            Self::ItemCategories => "item_categories",
            Self::Skills => "skills",
            Self::Ores => "ores",
            Self::Trees => "trees",
            Self::Gems => "gems",
            Self::Fish => "fish",
            Self::Logs => "logs",
            Self::AgilityCourses => "agility_courses",
            Self::Bones => "bones",
            Self::Runes => "runes",
            Self::Spells => "spells",
            Self::Crops => "crops",
            Self::ThievingNpcs => "thieving_npcs",
            Self::Enemies => "enemies",
            Self::Dungeons => "dungeons",
            Self::SkillingDungeons => "skilling_dungeons",
            Self::Bosses => "bosses",
            Self::Mercenaries => "mercenaries",
            Self::Equipment => "equipment",
            Self::EquipmentSets => "equipment_sets",
            Self::Blessings => "blessings",
            Self::SlayerTasks => "slayer_tasks",
            Self::SmithingRecipes => "smithing_recipes",
            Self::CookingRecipes => "cooking_recipes",
            Self::FletchingRecipes => "fletching_recipes",
            Self::CraftingRecipes => "crafting_recipes",
            Self::HerbloreRecipes => "herblore_recipes",
            Self::ConstructionRecipes => "construction_recipes",
            Self::Quests => "quests",
            Self::DailyQuests => "daily_quests",
            Self::WeeklyQuests => "weekly_quests",
            Self::GuildQuests => "guild_quests",
            Self::GuildDailyQuests => "guild_daily_quests",
            Self::SeasonalEvents => "seasonal_events",
            Self::Pets => "pets",
            Self::PetArena => "pet_arena",
            Self::Marketplace => "marketplace",
            Self::CarnivalPrizes => "carnival_prizes",
            Self::TownBuildings => "town_buildings",
            Self::HouseTiles => "house_tiles",
            Self::Tower => "tower",
            Self::TradeRoutes => "trade_routes",
            Self::PrestigeTrees => "prestige_trees",
            Self::Variables => "variables",
            Self::Curves => "curves",
            Self::Spheres => "spheres",
            Self::Effects => "effects",
        }
    }

    /// The table with this [`name`](Self::name).
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.name() == name)
    }

    pub fn storage(self) -> Storage {
        match self {
            Self::Skills
            | Self::Dungeons
            | Self::SkillingDungeons
            | Self::TradeRoutes
            | Self::ThievingNpcs
            | Self::PrestigeTrees => Storage::Keyed,
            Self::Mercenaries
            | Self::Blessings
            | Self::DailyQuests
            | Self::WeeklyQuests
            | Self::GuildDailyQuests => Storage::Ordered,
            Self::PetArena | Self::HouseTiles | Self::Tower | Self::Variables | Self::Curves => {
                Storage::Define
            }
            _ => Storage::Map,
        }
    }

    /// Whether the table is one object rather than keyed entries (`pet_arena`, `house_tiles`, `tower`).
    pub fn is_single(self) -> bool {
        matches!(self, Self::PetArena | Self::HouseTiles | Self::Tower)
    }

    /// The folder under `data/<ns>/` the table is read from: its name, or `defines` for a define section.
    pub fn dir(self) -> &'static str {
        match self.storage() {
            Storage::Define => DEFINES_DIR,
            _ => self.name(),
        }
    }

    /// The table read from the pack-relative `path`, with the namespace folder it sits in; `None` for a file
    /// that is not `data/<ns>/<table>/<file>.json`. A define file returns [`Table::Variables`] as a stand-in
    /// for the whole `defines` folder.
    #[expect(
        clippy::case_sensitive_file_extension_comparisons,
        reason = "content file names are lower case by contract"
    )]
    pub fn of_path(path: &str) -> Option<(&str, Self)> {
        let rest = path.strip_prefix(DATA_DIR)?.strip_prefix('/')?;
        let mut parts = rest.split('/');
        let (ns, dir, file) = (parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() || !file.ends_with(".json") || ns.is_empty() {
            return None;
        }
        let table = if dir == DEFINES_DIR {
            Self::Variables
        } else {
            Self::from_name(dir).filter(|t| t.storage() != Storage::Define)?
        };
        Some((ns, table))
    }
}

impl serde::Serialize for Table {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

impl<'de> serde::Deserialize<'de> for Table {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = <std::borrow::Cow<'de, str>>::deserialize(deserializer)?;
        Self::from_name(&name).ok_or_else(|| {
            serde::de::Error::custom(format!(
                "unknown table `{name}` (tables are named like `Content` fields)"
            ))
        })
    }
}

impl std::fmt::Display for Table {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}
