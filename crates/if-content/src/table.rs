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

/// How a table is stored in a layer. Paths are relative to the layer root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// One JSON object keyed by entry key.
    File(&'static str),
    /// One JSON array whose entries carry their key; read into a map.
    KeyedList(&'static str),
    /// One JSON array whose entries carry their id; read into a list that keeps file order.
    List(&'static str),
    /// A folder with one JSON object per file (`<folder>/<key>.json`).
    Family(&'static str),
    /// One JSON object that is a single entry.
    Single(&'static str),
}

impl Shape {
    /// The file, or for [`Shape::Family`] the folder.
    pub fn path(self) -> &'static str {
        match self {
            Self::File(p)
            | Self::KeyedList(p)
            | Self::List(p)
            | Self::Family(p)
            | Self::Single(p) => p,
        }
    }

    /// Whether the layer-relative `path` holds data of this table.
    #[expect(
        clippy::case_sensitive_file_extension_comparisons,
        reason = "content file names are lower case by contract"
    )]
    pub fn recognises(self, path: &str) -> bool {
        match self {
            Self::Family(dir) => path
                .strip_prefix(dir)
                .and_then(|rest| rest.strip_prefix('/'))
                .is_some_and(|name| !name.contains('/') && name.ends_with(".json")),
            other => path == other.path(),
        }
    }
}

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

    #[allow(
        clippy::enum_glob_use,
        reason = "one arm per table; the shape names are the point"
    )]
    pub fn shape(self) -> Shape {
        use Shape::*;
        match self {
            Self::ItemCategories => File("items.json"),
            Self::Skills => Family("skills"),
            Self::Ores => File("ores.json"),
            Self::Trees => File("trees.json"),
            Self::Gems => File("gems.json"),
            Self::Fish => File("fish.json"),
            Self::Logs => File("logs.json"),
            Self::AgilityCourses => File("agility_courses.json"),
            Self::Bones => File("bones.json"),
            Self::Runes => File("runes.json"),
            Self::Spells => File("spells.json"),
            Self::Crops => File("crops.json"),
            Self::ThievingNpcs => KeyedList("thieving_npcs.json"),
            Self::Enemies => File("enemies.json"),
            Self::Dungeons => Family("dungeons"),
            Self::SkillingDungeons => Family("skilling_dungeons"),
            Self::Bosses => File("raid_bosses.json"),
            Self::Mercenaries => List("mercenaries.json"),
            Self::Equipment => File("equipment.json"),
            Self::EquipmentSets => File("equipment_sets.json"),
            Self::Blessings => List("blessings.json"),
            Self::SlayerTasks => File("slayer_tasks.json"),
            Self::SmithingRecipes => File("recipes/smithing.json"),
            Self::CookingRecipes => File("recipes/cooking.json"),
            Self::FletchingRecipes => File("recipes/fletching.json"),
            Self::CraftingRecipes => File("recipes/crafting.json"),
            Self::HerbloreRecipes => File("recipes/herblore.json"),
            Self::ConstructionRecipes => File("recipes/construction.json"),
            Self::Quests => File("quests.json"),
            Self::DailyQuests => List("daily_quests.json"),
            Self::WeeklyQuests => List("weekly_quests.json"),
            Self::GuildQuests => File("guild_quests.json"),
            Self::GuildDailyQuests => List("guild_daily_quests.json"),
            Self::SeasonalEvents => File("seasonal_events.json"),
            Self::Pets => File("pets.json"),
            Self::PetArena => Single("pet_arena.json"),
            Self::Marketplace => File("marketplace.json"),
            Self::CarnivalPrizes => File("carnival_prizes.json"),
            Self::TownBuildings => File("buildings.json"),
            Self::HouseTiles => Single("house_tiles.json"),
            Self::Tower => Single("tower.json"),
            Self::TradeRoutes => Family("trade_routes"),
            Self::PrestigeTrees => KeyedList("prestige_paths.json"),
            Self::Variables => File("variables.json"),
            Self::Curves => File("curves.json"),
            Self::Spheres => File("spheres.json"),
            Self::Effects => File("effects.json"),
        }
    }

    /// The file an entry of this table is normally stored in (`quests.json`, `dungeons/spider_den.json`).
    pub fn default_file(self, key: &str) -> String {
        match self.shape() {
            Shape::Family(dir) => format!("{dir}/{key}.json"),
            other => other.path().to_owned(),
        }
    }

    /// Whether any table reads the layer-relative `path`.
    pub fn recognises(path: &str) -> bool {
        Self::ALL.iter().any(|t| t.shape().recognises(path))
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
