#![allow(
    clippy::wildcard_imports,
    reason = "the schema module re-exports every content type"
)]

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::value::RawValue;

use crate::KeyMap;
use crate::error::{ContentError, ValidationReport};
use crate::id::{Namespaces, qualify, reading_in};
use crate::layer::{Layer, OpenLayer};
use crate::pack::{PackInfo, PackKind};
use crate::schema::*;
use crate::source::ContentSource;
use crate::table::{DATA_DIR, DEFINES_DIR, Storage, Table};

/// The whole static game data set, typed. Immutable after loading.
///
/// Tables are keyed by entry id (`BTreeMap`, so iteration order is deterministic). Ids of the base pack's
/// namespace are bare (`iron_ore`); ids of other namespaces are qualified (`mymod:iron_ore`), see [`crate::id`].
///
/// Content is the merge of its packs ([layers](Layer)): the base first, then each mod; a later pack replaces
/// whole entries. [`Content::origin`] tells which pack and file every entry came from.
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
    packs: Vec<PackInfo>,
    origins: BTreeMap<Table, BTreeMap<Key, Origin>>,
}

/// Where an entry was defined: the last pack that set it, and the file inside that pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    /// Index into [`Content::packs`] (0 is the base).
    pub pack: usize,
    pub path: Cow<'static, str>,
}

impl Content {
    /// The `example` pack embedded in this crate (`sdk/content/example`): the documented sample and fallback base.
    #[cfg(feature = "embedded-content")]
    pub fn embedded() -> Result<Self, ContentError> {
        Self::embedded_with(&[])
    }

    /// The embedded `example` pack with `mods` loaded over it, in order (the last one wins).
    #[cfg(feature = "embedded-content")]
    pub fn embedded_with(mods: &[Layer<'_>]) -> Result<Self, ContentError> {
        Self::load(
            Layer::new(crate::pack::EXAMPLE, &crate::source::EmbeddedContent),
            mods,
        )
    }

    /// Loads one base pack folder (`sdk/content/android_base`) as the only pack.
    #[cfg(feature = "fs")]
    pub fn from_dir(path: impl Into<std::path::PathBuf>) -> Result<Self, ContentError> {
        Self::from_source(&crate::source::DirSource::new(path))
    }

    /// Loads one base pack from any source (Android assets, memory, a download, ...) as the only pack.
    pub fn from_source(src: &dyn ContentSource) -> Result<Self, ContentError> {
        Self::load(Layer::new("base", src), &[])
    }

    /// Checks every cross reference (spawns to enemies, recipe inputs to items, quest targets, ...).
    /// Every issue names layer, file and key.
    pub fn validate(&self) -> ValidationReport {
        crate::validate::run(self)
    }

    /// The loaded packs, base first.
    pub fn packs(&self) -> &[PackInfo] {
        &self.packs
    }

    /// The base pack's id, which is also the namespace whose ids are written bare.
    pub fn base_namespace(&self) -> &str {
        self.packs.first().map_or("", |p| p.id.as_str())
    }

    /// `key` in its canonical form: a bare key stays bare (the base namespace), and the base namespace written
    /// out (`android_base:iron_ore`) is dropped. Lookups by key go through this, so either form finds an entry.
    pub fn canonical<'k>(&self, key: &'k str) -> &'k str {
        key.strip_prefix(self.base_namespace())
            .and_then(|rest| rest.strip_prefix(':'))
            .unwrap_or(key)
    }

    /// Where the entry `key` of `table` was defined. Single-object tables (`pet_arena`, `house_tiles`) use
    /// the empty key.
    pub fn origin(&self, table: Table, key: &str) -> Option<&Origin> {
        self.origins.get(&table)?.get(self.canonical(key))
    }

    /// Whether `table` has an entry `key`. Single-object tables have no keyed entries.
    #[allow(
        clippy::enum_glob_use,
        reason = "one arm per table; the table names are the point"
    )]
    pub fn contains(&self, table: Table, key: &str) -> bool {
        use Table::*;
        let key = self.canonical(key);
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
        self.items.contains(self.canonical(item))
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
        let mut name = self.canonical(name);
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
            .filter(|(t, _)| !t.is_single())
            .flat_map(|(t, keys)| keys.keys().map(|k| (*t, k.as_str())))
    }

    /// Loads the `base` pack, then every mod in `mods` over it (ADR 0011).
    ///
    /// Every table is the folder `data/<ns>/<table>/` of a pack; its `.json` files are objects `id -> entry`
    /// read in path order. Within one pack an id may appear once per table. A later pack replaces whole entries,
    /// `null` removes one, and `replace_paths` drops a table's earlier entries first. Ordered tables sort by
    /// their `order` field, then id. Define files (`data/<ns>/defines/`) merge section by section. A `.json`
    /// file under `data/` that no table reads is an error unless ignored.
    pub fn load(base: Layer<'_>, mods: &[Layer<'_>]) -> Result<Self, ContentError> {
        let layers = std::iter::once(base)
            .chain(mods.iter().copied())
            .map(OpenLayer::open)
            .collect::<Result<Vec<_>, _>>()?;
        if layers[0].info.kind != PackKind::Base {
            return Err(ContentError::WrongKind {
                id: layers[0].info.id.clone(),
                expected: "base",
            });
        }
        if let Some(l) = layers[1..].iter().find(|l| l.info.kind != PackKind::Mod) {
            return Err(ContentError::WrongKind {
                id: l.info.id.clone(),
                expected: "mod",
            });
        }
        if let Some(l) = layers.iter().find(|l| l.unknown.is_some()) {
            return Err(ContentError::UnknownFile {
                layer: l.info.id.clone(),
                path: l.unknown.clone().unwrap_or_default(),
            });
        }
        let base_ns: Arc<str> = Arc::from(layers[0].info.id.as_str());
        let mut l = Loader {
            layers,
            base_ns,
            origins: BTreeMap::new(),
        };
        let defines = l.defines()?;
        let mut content = Self {
            item_categories: l.map(Table::ItemCategories)?,
            skills: l.keyed(Table::Skills, |s: &SkillData| s.name.as_str())?,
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
            thieving_npcs: l.keyed(Table::ThievingNpcs, |n: &ThievingNpcData| n.key.as_str())?,
            enemies: l.map(Table::Enemies)?,
            dungeons: l.keyed(Table::Dungeons, |d: &DungeonData| d.name.as_str())?,
            skilling_dungeons: l.keyed(Table::SkillingDungeons, |d: &SkillingDungeonData| {
                d.name.as_str()
            })?,
            bosses: l.map(Table::Bosses)?,
            mercenaries: l.ordered(Table::Mercenaries, |m: &MercenaryData| m.id.as_str())?,
            equipment: l.map(Table::Equipment)?,
            equipment_sets: l.map(Table::EquipmentSets)?,
            blessings: l.ordered(Table::Blessings, |b: &BlessingData| b.key.as_str())?,
            slayer_tasks: l.map(Table::SlayerTasks)?,
            smithing_recipes: l.map(Table::SmithingRecipes)?,
            cooking_recipes: l.map(Table::CookingRecipes)?,
            fletching_recipes: l.map(Table::FletchingRecipes)?,
            crafting_recipes: l.map(Table::CraftingRecipes)?,
            herblore_recipes: l.map(Table::HerbloreRecipes)?,
            construction_recipes: l.map(Table::ConstructionRecipes)?,
            quests: l.map(Table::Quests)?,
            daily_quests: l.ordered(Table::DailyQuests, |q: &DailyQuestTemplate| q.id.as_str())?,
            weekly_quests: l
                .ordered(Table::WeeklyQuests, |q: &WeeklyQuestTemplate| q.id.as_str())?,
            guild_quests: l.map(Table::GuildQuests)?,
            guild_daily_quests: l.ordered(Table::GuildDailyQuests, |q: &GuildDailyTemplate| {
                q.id.as_str()
            })?,
            seasonal_events: l.map(Table::SeasonalEvents)?,
            pets: l.map(Table::Pets)?,
            pet_arena: defines.pet_arena,
            marketplace: l.map(Table::Marketplace)?,
            carnival_prizes: l.map(Table::CarnivalPrizes)?,
            town_buildings: l.map(Table::TownBuildings)?,
            house_tiles: defines.house_tiles,
            tower: defines.tower,
            trade_routes: l
                .keyed::<TradeRouteId, _>(Table::TradeRoutes, |r: &TradeRouteData| r.id.as_str())?
                .into_inner()
                .into_values()
                .collect(),
            prestige_trees: l.keyed(Table::PrestigeTrees, |t: &PrestigeSkillTreeData| {
                t.skill.as_str()
            })?,
            variables: defines.variables,
            curves: defines.curves,
            spheres: l.map(Table::Spheres)?,
            effects: l.map(Table::Effects)?,
            items: BTreeSet::new(),
            packs: Vec::new(),
            origins: BTreeMap::new(),
        };
        content.trade_routes.sort_by_key(|r| r.level_required);
        content.packs = l.layers.into_iter().map(|l| l.info).collect();
        content.origins = l.origins;
        content.fold_legacy();
        content.items = crate::validate::item_universe(&content);
        Ok(content)
    }
}

/// What a table key must offer to be read from content: a typed ID (see [`crate::id`]) or a plain key.
trait ContentKey: Clone + Ord + AsRef<str> + From<String> {}

impl<K> ContentKey for K where K: Clone + Ord + AsRef<str> + From<String> {}

/// Only the `order` of an ordered entry, read before the entry itself.
#[derive(Deserialize)]
struct OrderOnly {
    #[serde(default)]
    order: Option<i64>,
}

/// One merged entry before deserialization: its JSON text and the file that set it.
struct RawEntry {
    json: Box<RawValue>,
    pack: usize,
    ns: Arc<str>,
    path: Arc<str>,
    order: Option<i64>,
}

/// One file of `data/<ns>/defines/`: any of the sections, each optional.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DefinesFile {
    pet_arena: Option<PetArenaData>,
    house_tiles: Option<HouseTilesData>,
    tower: Option<TowerData>,
    variables: Option<VariablesFile>,
    curves: Option<KeyMap<String, Option<CurveData>>>,
}

/// The merged define sections.
struct Defines {
    pet_arena: PetArenaData,
    house_tiles: HouseTilesData,
    tower: TowerData,
    variables: KeyMap<VariableId, VariableData>,
    curves: KeyMap<CurveId, CurveData>,
}

/// The merge of all packs, table by table.
struct Loader<'a> {
    layers: Vec<OpenLayer<'a>>,
    base_ns: Arc<str>,
    origins: BTreeMap<Table, BTreeMap<Key, Origin>>,
}

impl Loader<'_> {
    /// Parses one data file with bare ids resolved in the file's namespace.
    fn parse<T: DeserializeOwned>(
        &self,
        layer: usize,
        ns: &str,
        path: &str,
    ) -> Result<T, ContentError> {
        let l = &self.layers[layer];
        let text = l.read(path)?;
        let namespaces = Namespaces {
            file: Arc::from(ns),
            base: Arc::clone(&self.base_ns),
        };
        reading_in(&namespaces, || serde_json::from_str(&text)).map_err(|source| {
            ContentError::Parse {
                layer: l.info.id.clone(),
                path: path.to_owned(),
                source,
            }
        })
    }

    fn key<K: ContentKey>(&self, raw: &str, ns: &str) -> K {
        K::from(qualify(raw, ns, &self.base_ns).into_owned())
    }

    fn record(&mut self, table: Table, key: &str, origin: Option<Origin>) {
        let table = self.origins.entry(table).or_default();
        match origin {
            Some(o) => table.insert(key.to_owned(), o),
            None => table.remove(key),
        };
    }

    /// The merged entries of `table` (ADR 0011): pack by pack, a later entry replaces the earlier one whole,
    /// `null` removes it, and `replace_paths` drops the earlier entries first. Entries stay unparsed JSON until
    /// the merge is done, so each surviving entry is deserialized once, in the namespace of the file that set
    /// it. Rejects an id defined twice within one pack.
    fn merged(&mut self, table: Table) -> Result<BTreeMap<String, RawEntry>, ContentError> {
        let mut merged: BTreeMap<String, RawEntry> = BTreeMap::new();
        let ordered = table.storage() == Storage::Ordered;
        for layer in 0..self.layers.len() {
            if self.layers[layer].replaces(table) {
                merged.clear();
                self.origins.remove(&table);
            }
            let files: Vec<(String, String)> = self.layers[layer]
                .files(table)
                .iter()
                .map(|f| (f.ns.clone(), f.path.clone()))
                .collect();
            let mut seen = BTreeSet::new();
            for (ns, path) in files {
                let entries: KeyMap<String, Option<Box<RawValue>>> =
                    self.parse(layer, &ns, &path)?;
                // Shared by every entry of the file.
                let (file_ns, file_path): (Arc<str>, Arc<str>) =
                    (Arc::from(ns.as_str()), Arc::from(path.as_str()));
                for (raw, value) in entries {
                    let key = qualify(&raw, &ns, &self.base_ns).into_owned();
                    if !seen.insert(key.clone()) {
                        return Err(ContentError::DuplicateKey {
                            layer: self.layers[layer].info.id.clone(),
                            path,
                            key,
                        });
                    }
                    let Some(json) = value else {
                        self.record(table, &key, None);
                        merged.remove(&key);
                        continue;
                    };
                    let mut order = None;
                    if ordered {
                        // An entry without `order` keeps the order of the entry it replaces.
                        order = serde_json::from_str::<OrderOnly>(json.get())
                            .map_err(|source| self.parse_error(layer, &path, source))?
                            .order
                            .or_else(|| merged.get(&key).and_then(|e| e.order));
                    }
                    let origin = Origin {
                        pack: layer,
                        path: Cow::Owned(path.clone()),
                    };
                    self.record(table, &key, Some(origin));
                    let entry = RawEntry {
                        json,
                        pack: layer,
                        ns: Arc::clone(&file_ns),
                        path: Arc::clone(&file_path),
                        order,
                    };
                    merged.insert(key, entry);
                }
            }
        }
        Ok(merged)
    }

    fn parse_error(&self, layer: usize, path: &str, source: serde_json::Error) -> ContentError {
        ContentError::Parse {
            layer: self.layers[layer].info.id.clone(),
            path: path.to_owned(),
            source,
        }
    }

    /// Deserializes one merged entry in the namespace of the file it came from.
    fn entry<T: DeserializeOwned>(&self, e: &RawEntry) -> Result<T, ContentError> {
        let namespaces = Namespaces {
            file: Arc::clone(&e.ns),
            base: Arc::clone(&self.base_ns),
        };
        reading_in(&namespaces, || serde_json::from_str(e.json.get()))
            .map_err(|source| self.parse_error(e.pack, &e.path, source))
    }

    /// A table of entries keyed by id.
    fn map<K: ContentKey, T: DeserializeOwned>(
        &mut self,
        table: Table,
    ) -> Result<KeyMap<K, T>, ContentError> {
        let mut map = KeyMap::new();
        for (key, e) in self.merged(table)? {
            map.insert(K::from(key), self.entry(&e)?);
        }
        Ok(map)
    }

    /// Checks that an entry's own id field names its key.
    fn check_inner(
        &self,
        pack: usize,
        path: &str,
        key: &str,
        inner: &str,
    ) -> Result<(), ContentError> {
        let ns = path.split('/').nth(1).unwrap_or_default();
        if inner == key || qualify(inner, ns, &self.base_ns) == key {
            Ok(())
        } else {
            Err(ContentError::KeyMismatch {
                layer: self.layers[pack].info.id.clone(),
                path: path.to_owned(),
                key: key.to_owned(),
                inner: inner.to_owned(),
            })
        }
    }

    /// A table whose entries also carry their id in a field (`name`, `key`, ...), checked to match.
    fn keyed<K: ContentKey, T: DeserializeOwned>(
        &mut self,
        table: Table,
        inner: impl Fn(&T) -> &str,
    ) -> Result<KeyMap<K, T>, ContentError> {
        let mut map = KeyMap::new();
        for (key, e) in self.merged(table)? {
            let value: T = self.entry(&e)?;
            self.check_inner(e.pack, &e.path, &key, inner(&value))?;
            map.insert(K::from(key), value);
        }
        Ok(map)
    }

    /// A table kept as a list sorted by `order`, then id. An entry without `order` keeps the order of the
    /// entry it replaces, or goes last when it is new.
    fn ordered<T: DeserializeOwned>(
        &mut self,
        table: Table,
        inner: impl Fn(&T) -> &str,
    ) -> Result<Vec<T>, ContentError> {
        let mut list: Vec<(i64, String, T)> = Vec::new();
        for (key, e) in self.merged(table)? {
            // `order` is an unknown field to the entry type and is ignored there.
            let value: T = self.entry(&e)?;
            self.check_inner(e.pack, &e.path, &key, inner(&value))?;
            list.push((e.order.unwrap_or(i64::MAX), key, value));
        }
        list.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        Ok(list.into_iter().map(|(_, _, v)| v).collect())
    }

    /// `data/<ns>/defines/`: single objects replace whole, variables and curves merge by name; within a pack,
    /// a later file (by path) overrides an earlier one.
    fn defines(&mut self) -> Result<Defines, ContentError> {
        let (mut pet_arena, mut house_tiles, mut tower) = (None, None, None);
        let mut variables: KeyMap<VariableId, VariableData> = KeyMap::new();
        let mut curves: KeyMap<CurveId, CurveData> = KeyMap::new();
        for layer in 0..self.layers.len() {
            for table in [Table::Variables, Table::Curves] {
                if self.layers[layer].replaces(table) {
                    match table {
                        Table::Variables => variables.clear(),
                        _ => curves.clear(),
                    }
                    self.origins.remove(&table);
                }
            }
            let files: Vec<(String, String)> = self.layers[layer]
                .files(Table::Variables)
                .iter()
                .map(|f| (f.ns.clone(), f.path.clone()))
                .collect();
            for (ns, path) in files {
                let file: DefinesFile = self.parse(layer, &ns, &path)?;
                let origin = Origin {
                    pack: layer,
                    path: Cow::Owned(path.clone()),
                };
                if let Some(v) = file.pet_arena {
                    pet_arena = Some(v);
                    self.record(Table::PetArena, "", Some(origin.clone()));
                }
                if let Some(v) = file.house_tiles {
                    house_tiles = Some(v);
                    self.record(Table::HouseTiles, "", Some(origin.clone()));
                }
                if let Some(v) = file.tower {
                    tower = Some(v);
                    self.record(Table::Tower, "", Some(origin.clone()));
                }
                if let Some(blocks) = file.variables {
                    self.merge_variables(layer, &path, blocks, &mut variables)?;
                }
                let mut seen = BTreeSet::new();
                for (raw, value) in file.curves.unwrap_or_default() {
                    let key: CurveId = self.key(&raw, &ns);
                    if !seen.insert(key.clone()) {
                        return Err(ContentError::DuplicateKey {
                            layer: self.layers[layer].info.id.clone(),
                            path: path.clone(),
                            key: key.to_string(),
                        });
                    }
                    let o = value.is_some().then(|| origin.clone());
                    self.record(Table::Curves, key.as_str(), o);
                    match value {
                        Some(v) => curves.insert(key, v),
                        None => curves.remove(&key),
                    };
                }
            }
        }
        let base = self.layers[0].info.id.clone();
        let missing = |section: &str| ContentError::Missing {
            layer: base.clone(),
            path: format!("{DATA_DIR}/{base}/{DEFINES_DIR}/ (section `{section}`)"),
        };
        Ok(Defines {
            pet_arena: pet_arena.ok_or_else(|| missing("pet_arena"))?,
            house_tiles: house_tiles.ok_or_else(|| missing("house_tiles"))?,
            tower: tower.ok_or_else(|| missing("tower"))?,
            variables,
            curves,
        })
    }

    /// One `variables` section: blocks by type, merged by name; a name in two blocks of one file is an error.
    fn merge_variables(
        &mut self,
        layer: usize,
        path: &str,
        file: VariablesFile,
        map: &mut KeyMap<VariableId, VariableData>,
    ) -> Result<(), ContentError> {
        let mut seen = BTreeSet::new();
        let blocks = [
            (VarKind::Int, file.int),
            (VarKind::Float, file.float),
            (VarKind::Bool, file.bool),
            (VarKind::String, file.string),
        ];
        for (kind, block) in blocks {
            // The keys are typed ids, already resolved in the file's namespace while parsing.
            for (key, value) in block {
                if !seen.insert(key.clone()) {
                    return Err(ContentError::DuplicateKey {
                        layer: self.layers[layer].info.id.clone(),
                        path: path.to_owned(),
                        key: key.to_string(),
                    });
                }
                let origin = value.is_some().then(|| Origin {
                    pack: layer,
                    path: Cow::Owned(path.to_owned()),
                });
                self.record(Table::Variables, key.as_str(), origin);
                match value.map(|v| VariableData { kind, ..v }) {
                    Some(v) => map.insert(key, v),
                    None => map.remove(&key),
                };
            }
        }
        Ok(())
    }
}
