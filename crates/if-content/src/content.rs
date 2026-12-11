#![allow(
    clippy::wildcard_imports,
    reason = "the schema module re-exports every content type"
)]

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use serde::de::DeserializeOwned;

use crate::KeyMap;
use crate::error::{ContentError, ValidationReport};
use crate::layer::{Layer, LayerInfo, OpenLayer};
use crate::schema::*;
use crate::source::ContentSource;
use crate::table::{Shape, Table};

/// The whole static game data set, typed. Immutable after loading.
///
/// Tables are keyed by the object's key (`BTreeMap`, so iteration order is deterministic). Directory
/// families (`dungeons/`, `skills/`, ...) are keyed by the `name` inside each file, like Android does.
///
/// Content is the merge of its [layers](Layer): the base first, then each mod; a later layer replaces whole
/// entries. [`Content::origin`] tells which layer and file every entry came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Content {
    /// `items.json`: item categories (`ores`, `bars`, `weapons`, ...) and their item keys.
    pub item_categories: KeyMap<ItemCategoryId, Vec<ItemId>>,
    pub skills: KeyMap<SkillId, SkillData>,
    pub ores: KeyMap<ItemId, OreData>,
    pub trees: KeyMap<TreeId, TreeData>,
    pub gems: KeyMap<ItemId, GemData>,
    pub fish: KeyMap<ItemId, FishData>,
    pub logs: KeyMap<ItemId, LogData>,
    pub agility_courses: KeyMap<AgilityCourseId, AgilityCourseData>,
    pub bones: KeyMap<ItemId, BoneData>,
    pub runes: KeyMap<ItemId, RuneData>,
    pub spells: KeyMap<SpellId, SpellData>,
    pub crops: KeyMap<ItemId, CropData>,
    pub thieving_npcs: KeyMap<ThievingNpcId, ThievingNpcData>,
    pub enemies: KeyMap<EnemyId, EnemyData>,
    pub dungeons: KeyMap<DungeonId, DungeonData>,
    pub skilling_dungeons: KeyMap<SkillingDungeonId, SkillingDungeonData>,
    /// `raid_bosses.json`: bosses and raid bosses.
    pub bosses: KeyMap<BossId, BossData>,
    pub mercenaries: Vec<MercenaryData>,
    pub equipment: KeyMap<ItemId, EquipmentData>,
    pub equipment_sets: KeyMap<EquipmentSetId, EquipmentSetData>,
    pub blessings: Vec<BlessingData>,
    pub slayer_tasks: KeyMap<EnemyId, SlayerTaskData>,
    pub smithing_recipes: KeyMap<RecipeId, SmithingRecipe>,
    pub cooking_recipes: KeyMap<RecipeId, CookingRecipe>,
    pub fletching_recipes: KeyMap<RecipeId, FletchingRecipe>,
    pub crafting_recipes: KeyMap<RecipeId, CraftingRecipe>,
    pub herblore_recipes: KeyMap<RecipeId, HerbloreRecipe>,
    pub construction_recipes: KeyMap<RecipeId, ConstructionRecipe>,
    pub quests: KeyMap<QuestId, QuestData>,
    pub daily_quests: Vec<DailyQuestTemplate>,
    pub weekly_quests: Vec<WeeklyQuestTemplate>,
    pub guild_quests: KeyMap<GuildQuestId, GuildQuestData>,
    pub guild_daily_quests: Vec<GuildDailyTemplate>,
    pub seasonal_events: KeyMap<SeasonalEventId, SeasonalEventData>,
    pub pets: KeyMap<PetId, PetData>,
    pub pet_arena: PetArenaData,
    pub marketplace: KeyMap<MarketCategoryId, MarketplaceCategory>,
    pub carnival_prizes: KeyMap<CarnivalPrizeId, CarnivalPrize>,
    pub town_buildings: KeyMap<BuildingId, TownBuildingData>,
    pub house_tiles: HouseTilesData,
    pub tower: TowerData,
    /// Trade routes sorted by `level_required`.
    pub trade_routes: Vec<TradeRouteData>,
    /// Prestige trees keyed by skill.
    pub prestige_trees: KeyMap<SkillId, PrestigeSkillTreeData>,
    /// Named numbers other content refers to; read through [`Content::variable`].
    pub variables: KeyMap<VariableId, VariableData>,
    pub curves: KeyMap<CurveId, CurveData>,
    pub spheres: KeyMap<SphereId, SphereData>,
    pub effects: KeyMap<EffectId, EffectData>,
    /// Every key an inventory can hold, collected once at load.
    items: BTreeSet<ItemId>,
    layers: Vec<LayerInfo>,
    origins: BTreeMap<Table, BTreeMap<Key, Origin>>,
}

/// Where an entry was defined: the last layer that set it, and the file inside that layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    /// Index into [`Content::layers`] (0 is the base).
    pub layer: usize,
    pub path: Cow<'static, str>,
}

impl Content {
    /// The content shipped with this crate (the `sdk/content` directory, embedded at build time).
    #[cfg(feature = "embedded-content")]
    pub fn embedded() -> Result<Self, ContentError> {
        Self::embedded_with(&[])
    }

    /// The embedded content with `mods` loaded over it, in order (the last one wins).
    #[cfg(feature = "embedded-content")]
    pub fn embedded_with(mods: &[Layer<'_>]) -> Result<Self, ContentError> {
        Self::load(Layer::new("base", &crate::source::EmbeddedContent), mods)
    }

    /// Loads content from a directory with the same layout as `sdk/content` (mods, tests) as the only layer.
    #[cfg(feature = "fs")]
    pub fn from_dir(path: impl Into<std::path::PathBuf>) -> Result<Self, ContentError> {
        Self::from_source(&crate::source::DirSource::new(path))
    }

    /// Loads content from any source (Android assets, memory, a download, ...) as the only layer.
    pub fn from_source(src: &dyn ContentSource) -> Result<Self, ContentError> {
        Self::load(Layer::new("base", src), &[])
    }

    /// Checks every cross reference (spawns to enemies, recipe inputs to items, quest targets, ...).
    /// Every issue names layer, file and key.
    pub fn validate(&self) -> ValidationReport {
        crate::validate::run(self)
    }

    /// The loaded layers, base first.
    pub fn layers(&self) -> &[LayerInfo] {
        &self.layers
    }

    /// The content format version declared by the base layer's manifest.
    pub fn content_version(&self) -> Option<u32> {
        self.layers.first().and_then(|l| l.content_version)
    }

    /// Where the entry `key` of `table` was defined. Single-object tables (`pet_arena`, `house_tiles`) use
    /// the empty key.
    pub fn origin(&self, table: Table, key: &str) -> Option<&Origin> {
        self.origins.get(&table)?.get(key)
    }

    /// Whether `table` has an entry `key`. Single-object tables have no keyed entries.
    #[allow(
        clippy::enum_glob_use,
        reason = "one arm per table; the table names are the point"
    )]
    pub fn contains(&self, table: Table, key: &str) -> bool {
        use Table::*;
        match table {
            ItemCategories => self.item_categories.contains_key(key),
            Skills => self.skills.contains_key(key),
            Ores => self.ores.contains_key(key),
            Trees => self.trees.contains_key(key),
            Gems => self.gems.contains_key(key),
            Fish => self.fish.contains_key(key),
            Logs => self.logs.contains_key(key),
            AgilityCourses => self.agility_courses.contains_key(key),
            Bones => self.bones.contains_key(key),
            Runes => self.runes.contains_key(key),
            Spells => self.spells.contains_key(key),
            Crops => self.crops.contains_key(key),
            ThievingNpcs => self.thieving_npcs.contains_key(key),
            Enemies => self.enemies.contains_key(key),
            Dungeons => self.dungeons.contains_key(key),
            SkillingDungeons => self.skilling_dungeons.contains_key(key),
            Bosses => self.bosses.contains_key(key),
            Mercenaries => self.mercenaries.iter().any(|m| m.id == key),
            Equipment => self.equipment.contains_key(key),
            EquipmentSets => self.equipment_sets.contains_key(key),
            Blessings => self.blessings.iter().any(|b| b.key == key),
            SlayerTasks => self.slayer_tasks.contains_key(key),
            SmithingRecipes => self.smithing_recipes.contains_key(key),
            CookingRecipes => self.cooking_recipes.contains_key(key),
            FletchingRecipes => self.fletching_recipes.contains_key(key),
            CraftingRecipes => self.crafting_recipes.contains_key(key),
            HerbloreRecipes => self.herblore_recipes.contains_key(key),
            ConstructionRecipes => self.construction_recipes.contains_key(key),
            Quests => self.quests.contains_key(key),
            DailyQuests => self.daily_quests.iter().any(|q| q.id == key),
            WeeklyQuests => self.weekly_quests.iter().any(|q| q.id == key),
            GuildQuests => self.guild_quests.contains_key(key),
            GuildDailyQuests => self.guild_daily_quests.iter().any(|q| q.id == key),
            SeasonalEvents => self.seasonal_events.contains_key(key),
            Pets => self.pets.contains_key(key),
            Marketplace => self.marketplace.contains_key(key),
            CarnivalPrizes => self.carnival_prizes.contains_key(key),
            TownBuildings => self.town_buildings.contains_key(key),
            TradeRoutes => self.trade_routes.iter().any(|r| r.id == key),
            PrestigeTrees => self.prestige_trees.contains_key(key),
            Variables => self.variables.contains_key(key),
            Curves => self.curves.contains_key(key),
            Spheres => self.spheres.contains_key(key),
            Effects => self.effects.contains_key(key),
            PetArena | HouseTiles | Tower => false,
        }
    }

    pub(crate) fn items(&self) -> &BTreeSet<ItemId> {
        &self.items
    }

    /// Whether `item` is something an inventory can hold.
    pub fn has_item(&self, item: &str) -> bool {
        self.items.contains(item)
    }

    /// The number behind the `int` or `float` variable `name`, following references; `None` when it is no
    /// number or the chain does not end in one (see [`Content::validate`]).
    pub fn variable(&self, name: &str) -> Option<f64> {
        self.resolve_variable(name).ok()
    }

    /// The `bool` variable `name`.
    pub fn flag(&self, name: &str) -> Option<bool> {
        match self.resolve_value(name) {
            Ok(VarValue::Bool(b)) => Some(*b),
            _ => None,
        }
    }

    /// The `string` variable `name`.
    pub fn text(&self, name: &str) -> Option<&str> {
        match self.resolve_value(name) {
            Ok(VarValue::Text(t)) => Some(t),
            _ => None,
        }
    }

    /// The value of `num`: the literal, or the variable it refers to.
    pub fn number(&self, num: &Num) -> Option<f64> {
        match num {
            Num::Lit(n) => Some(*n),
            Num::Var { var } => self.variable(var.as_str()),
        }
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "content numbers are far below 2^52"
    )]
    pub(crate) fn resolve_variable(&self, name: &str) -> Result<f64, String> {
        match self.resolve_value(name)? {
            VarValue::Int(n) => Ok(*n as f64),
            VarValue::Float(n) if n.is_finite() => Ok(*n),
            VarValue::Float(_) => Err(format!("variable `{name}` is not a finite number")),
            _ => Err(format!("variable `{name}` is not a number")),
        }
    }

    /// The literal that `name` stands for, of a type its block allows.
    pub(crate) fn resolve_value(&self, name: &str) -> Result<&VarValue, String> {
        let mut seen = BTreeSet::new();
        let mut name = name;
        let mut kind: Option<VarKind> = None;
        loop {
            if !seen.insert(name) {
                return Err(format!(
                    "variables refer to each other in a cycle through `{name}`"
                ));
            }
            let Some(v) = self.variables.get(name) else {
                return Err(format!("unknown variable `{name}`"));
            };
            if let Some(kind) = kind
                && !kind.accepts(v.kind)
            {
                return Err(format!("variable `{name}` has another type"));
            }
            kind = Some(v.kind);
            let fits = match &v.value {
                VarValue::Var { var } => {
                    name = var.as_str();
                    continue;
                }
                VarValue::Bool(_) => v.kind == VarKind::Bool,
                VarValue::Int(_) => matches!(v.kind, VarKind::Int | VarKind::Float),
                VarValue::Float(_) => v.kind == VarKind::Float,
                VarValue::Text(_) => v.kind == VarKind::String,
            };
            return if fits {
                Ok(&v.value)
            } else {
                Err(format!("variable `{name}` does not match its block"))
            };
        }
    }

    /// Every keyed entry of every table, with the table it belongs to.
    pub(crate) fn entry_keys(&self) -> impl Iterator<Item = (Table, &str)> {
        self.origins
            .iter()
            .filter(|(t, _)| !matches!(t.shape(), Shape::Single(_)))
            .flat_map(|(t, keys)| keys.keys().map(|k| (*t, k.as_str())))
    }

    /// Loads the `base` layer, then every mod in `mods` over it.
    ///
    /// Every table file of the base must exist; mods may be partial. Within each layer, an object entry
    /// replaces the entry with the same key and `null` removes it; a folder-family file replaces the entry
    /// named by its `name` and a file containing `null` removes the entry named by its file stem; list
    /// files (`mercenaries.json`, ...) replace entries with the same id and append new ones; single-object
    /// files replace the object. A `.json` file that no table reads is an error unless ignored.
    pub fn load(base: Layer<'_>, mods: &[Layer<'_>]) -> Result<Self, ContentError> {
        let layers = std::iter::once(base)
            .chain(mods.iter().copied())
            .map(OpenLayer::open)
            .collect::<Result<Vec<_>, _>>()?;
        let mut l = Loader {
            layers,
            origins: BTreeMap::new(),
        };
        let mut content = Self {
            item_categories: l.map(Table::ItemCategories)?,
            skills: l.family(Table::Skills, |s: &SkillData| s.name.clone())?,
            ores: l.map(Table::Ores)?,
            trees: l.map(Table::Trees)?,
            gems: l.map(Table::Gems)?,
            fish: l.map(Table::Fish)?,
            logs: l.map(Table::Logs)?,
            agility_courses: l.map(Table::AgilityCourses)?,
            bones: l.map(Table::Bones)?,
            runes: l.map(Table::Runes)?,
            spells: l.map(Table::Spells)?,
            crops: l.map(Table::Crops)?,
            thieving_npcs: keyed(l.list(Table::ThievingNpcs, |n: &ThievingNpcData| n.key.clone())?),
            enemies: l.map(Table::Enemies)?,
            dungeons: l.family(Table::Dungeons, |d: &DungeonData| d.name.clone())?,
            skilling_dungeons: l.family(Table::SkillingDungeons, |d: &SkillingDungeonData| {
                d.name.clone()
            })?,
            bosses: l.map(Table::Bosses)?,
            mercenaries: values(l.list(Table::Mercenaries, |m: &MercenaryData| m.id.clone())?),
            equipment: l.map(Table::Equipment)?,
            equipment_sets: l.map(Table::EquipmentSets)?,
            blessings: values(l.list(Table::Blessings, |b: &BlessingData| b.key.clone())?),
            slayer_tasks: l.map(Table::SlayerTasks)?,
            smithing_recipes: l.map(Table::SmithingRecipes)?,
            cooking_recipes: l.map(Table::CookingRecipes)?,
            fletching_recipes: l.map(Table::FletchingRecipes)?,
            crafting_recipes: l.map(Table::CraftingRecipes)?,
            herblore_recipes: l.map(Table::HerbloreRecipes)?,
            construction_recipes: l.map(Table::ConstructionRecipes)?,
            quests: l.map(Table::Quests)?,
            daily_quests: values(
                l.list(Table::DailyQuests, |q: &DailyQuestTemplate| q.id.clone())?,
            ),
            weekly_quests: values(
                l.list(Table::WeeklyQuests, |q: &WeeklyQuestTemplate| q.id.clone())?,
            ),
            guild_quests: l.map(Table::GuildQuests)?,
            guild_daily_quests: values(
                l.list(Table::GuildDailyQuests, |q: &GuildDailyTemplate| {
                    q.id.clone()
                })?,
            ),
            seasonal_events: l.map(Table::SeasonalEvents)?,
            pets: l.map(Table::Pets)?,
            pet_arena: l.single(Table::PetArena)?,
            marketplace: l.map(Table::Marketplace)?,
            carnival_prizes: l.map(Table::CarnivalPrizes)?,
            town_buildings: l.map(Table::TownBuildings)?,
            house_tiles: l.single(Table::HouseTiles)?,
            tower: l.single(Table::Tower)?,
            trade_routes: l
                .family(Table::TradeRoutes, |r: &TradeRouteData| r.id.clone())?
                .into_inner()
                .into_values()
                .collect(),
            prestige_trees: keyed(l.list(Table::PrestigeTrees, |t: &PrestigeSkillTreeData| {
                t.skill.clone()
            })?),
            variables: l.variables()?,
            curves: l.map(Table::Curves)?,
            spheres: l.map(Table::Spheres)?,
            effects: l.map(Table::Effects)?,
            items: BTreeSet::new(),
            layers: Vec::new(),
            origins: BTreeMap::new(),
        };
        l.check_unknown_files()?;
        content.trade_routes.sort_by_key(|r| r.level_required);
        content.layers = l.layers.into_iter().map(|l| l.info).collect();
        content.origins = l.origins;
        content.fold_legacy();
        content.items = crate::validate::item_universe(&content);
        Ok(content)
    }
}

fn keyed<K: Ord, T>(list: Vec<(K, T)>) -> KeyMap<K, T> {
    list.into_iter().collect()
}

fn values<K, T>(list: Vec<(K, T)>) -> Vec<T> {
    list.into_iter().map(|(_, v)| v).collect()
}

/// What a table key must offer to be read from content: a typed ID (see [`crate::id`]).
trait ContentKey:
    Clone + Ord + std::fmt::Display + AsRef<str> + From<String> + serde::de::DeserializeOwned
{
}

impl<K> ContentKey for K where
    K: Clone + Ord + std::fmt::Display + AsRef<str> + From<String> + serde::de::DeserializeOwned
{
}

/// The merge of all layers, table by table.
struct Loader<'a> {
    layers: Vec<OpenLayer<'a>>,
    origins: BTreeMap<Table, BTreeMap<Key, Origin>>,
}

impl Loader<'_> {
    fn parse<T: DeserializeOwned>(&self, layer: usize, path: &str) -> Result<T, ContentError> {
        let l = &self.layers[layer];
        serde_json::from_str(&l.read(path)?).map_err(|source| ContentError::Parse {
            layer: l.info.name.clone(),
            path: path.to_owned(),
            source,
        })
    }

    /// The layers that carry the file `path`; the base must.
    fn layers_with(&self, path: &str) -> Result<Vec<usize>, ContentError> {
        if !self.layers[0].has(path) {
            return Err(ContentError::Missing {
                layer: self.layers[0].info.name.clone(),
                path: path.to_owned(),
            });
        }
        Ok((0..self.layers.len())
            .filter(|&i| self.layers[i].has(path))
            .collect())
    }

    fn record(&mut self, table: Table, key: &str, origin: Option<Origin>) {
        let table = self.origins.entry(table).or_default();
        match origin {
            Some(o) => table.insert(key.to_owned(), o),
            None => table.remove(key),
        };
    }

    /// Applies one layer's entry: `Some` replaces, `None` removes.
    fn apply<K: ContentKey, T>(
        &mut self,
        table: Table,
        map: &mut KeyMap<K, T>,
        key: K,
        value: Option<T>,
        origin: Origin,
    ) {
        if let Some(v) = value {
            self.record(table, key.as_ref(), Some(origin));
            map.insert(key, v);
        } else {
            self.record(table, key.as_ref(), None);
            map.remove(&key);
        }
    }

    /// A JSON object keyed by entry key ([`crate::table::Shape::File`]).
    fn map<K: ContentKey, T: DeserializeOwned>(
        &mut self,
        table: Table,
    ) -> Result<KeyMap<K, T>, ContentError> {
        let path = table.shape().path();
        let mut map = KeyMap::new();
        for layer in self.layers_with(path)? {
            let entries: KeyMap<K, Option<T>> = self.parse(layer, path)?;
            for (key, value) in entries {
                let origin = Origin {
                    layer,
                    path: Cow::Borrowed(path),
                };
                self.apply(table, &mut map, key, value, origin);
            }
        }
        Ok(map)
    }

    /// `variables.json`: blocks by type, merged by name across blocks and layers.
    fn variables(&mut self) -> Result<KeyMap<VariableId, VariableData>, ContentError> {
        let table = Table::Variables;
        let path = table.shape().path();
        let mut map = KeyMap::new();
        for layer in self.layers_with(path)? {
            let file: VariablesFile = self.parse(layer, path)?;
            let mut seen = BTreeSet::new();
            let blocks = [
                (VarKind::Int, file.int),
                (VarKind::Float, file.float),
                (VarKind::Bool, file.bool),
                (VarKind::String, file.string),
            ];
            for (kind, block) in blocks {
                for (key, value) in block {
                    if !seen.insert(key.clone()) {
                        return Err(ContentError::DuplicateKey {
                            layer: self.layers[layer].info.name.clone(),
                            path: path.to_owned(),
                            key: key.to_string(),
                        });
                    }
                    let origin = Origin {
                        layer,
                        path: Cow::Borrowed(path),
                    };
                    let value = value.map(|v| VariableData { kind, ..v });
                    self.apply(table, &mut map, key, value, origin);
                }
            }
        }
        Ok(map)
    }

    /// A folder with one object per file ([`crate::table::Shape::Family`]), keyed by `key`.
    fn family<K: ContentKey, T: DeserializeOwned>(
        &mut self,
        table: Table,
        key: impl Fn(&T) -> K,
    ) -> Result<KeyMap<K, T>, ContentError> {
        let shape = table.shape();
        let dir = shape.path();
        let mut map = KeyMap::new();
        for layer in 0..self.layers.len() {
            let files: Vec<String> = self.layers[layer]
                .files
                .iter()
                .filter(|f| shape.recognises(f))
                .cloned()
                .collect();
            let mut seen = BTreeSet::new();
            for path in files {
                let value: Option<T> = self.parse(layer, &path)?;
                let k = match &value {
                    Some(v) => key(v),
                    // `<dir>/<stem>.json` holding `null` removes the entry `<stem>`.
                    None => K::from(path[dir.len() + 1..path.len() - ".json".len()].to_owned()),
                };
                if !seen.insert(k.clone()) {
                    return Err(ContentError::DuplicateName {
                        layer: self.layers[layer].info.name.clone(),
                        dir: dir.to_owned(),
                        key: k.to_string(),
                    });
                }
                let origin = Origin {
                    layer,
                    path: Cow::Owned(path),
                };
                self.apply(table, &mut map, k, value, origin);
            }
        }
        Ok(map)
    }

    /// A JSON array of entries carrying their id (`List`, `KeyedList` shapes). A later layer
    /// replaces the entry with the same id in place and appends new ids; entries cannot be removed.
    fn list<K: ContentKey, T: DeserializeOwned>(
        &mut self,
        table: Table,
        key: impl Fn(&T) -> K,
    ) -> Result<Vec<(K, T)>, ContentError> {
        let path = table.shape().path();
        let mut list: Vec<(K, T)> = Vec::new();
        let mut index: BTreeMap<K, usize> = BTreeMap::new();
        for layer in self.layers_with(path)? {
            let entries: Vec<T> = self.parse(layer, path)?;
            let mut seen = BTreeSet::new();
            for value in entries {
                let k = key(&value);
                if !seen.insert(k.clone()) {
                    return Err(ContentError::DuplicateKey {
                        layer: self.layers[layer].info.name.clone(),
                        path: path.to_owned(),
                        key: k.to_string(),
                    });
                }
                let origin = Origin {
                    layer,
                    path: Cow::Borrowed(path),
                };
                self.record(table, k.as_ref(), Some(origin));
                if let Some(&i) = index.get(&k) {
                    list[i].1 = value;
                } else {
                    index.insert(k.clone(), list.len());
                    list.push((k, value));
                }
            }
        }
        Ok(list)
    }

    /// A file that is one object ([`crate::table::Shape::Single`]); a later layer replaces it whole.
    fn single<T: DeserializeOwned>(&mut self, table: Table) -> Result<T, ContentError> {
        let path = table.shape().path();
        let mut value = None;
        for layer in self.layers_with(path)? {
            value = Some(self.parse(layer, path)?);
            let origin = Origin {
                layer,
                path: Cow::Borrowed(path),
            };
            self.record(table, "", Some(origin));
        }
        value.ok_or_else(|| ContentError::Missing {
            layer: self.layers[0].info.name.clone(),
            path: path.to_owned(),
        })
    }

    /// Every `.json` file a layer carries must belong to a table (or be ignored).
    #[expect(
        clippy::case_sensitive_file_extension_comparisons,
        reason = "content file names are lower case by contract"
    )]
    fn check_unknown_files(&self) -> Result<(), ContentError> {
        for l in &self.layers {
            if let Some(path) = l
                .files
                .iter()
                .find(|f| f.ends_with(".json") && !Table::recognises(f))
            {
                return Err(ContentError::UnknownFile {
                    layer: l.info.name.clone(),
                    path: path.clone(),
                });
            }
        }
        Ok(())
    }
}
