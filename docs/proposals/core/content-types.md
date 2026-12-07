# Proposal: Game-data JSON types and loader (`data/json/*`, `GameDataRepository`)

- **Decision:** adapted
- **Fidelity:** adapted
- **Reference:** IdleFantasy-android @ `acb5e30`

## Origin

- **Source:**
  - `app/src/main/kotlin/com/fantasyidler/data/json/*.kt` (the `@Serializable` data classes; 32 files, one of them
    out of scope: `ThemeData.kt`)
  - `app/src/main/kotlin/com/fantasyidler/repository/GameDataRepository.kt:62-416` (loading, caching, a few derived
    tables)
  - `app/src/main/kotlin/com/fantasyidler/di/AppModule.kt:24-29` (the `Json` configuration)
  - `app/src/main/kotlin/com/fantasyidler/repository/CarnivalRepository.kt:16-18` (the one loader outside
    `GameDataRepository`)
  - `app/src/main/kotlin/com/fantasyidler/data/model/PlayerModels.kt:781-821` (`Skills`, the canonical skill-key
    list that the JSON refers to but does not define)
  - `app/src/main/assets/data/**` (33 top-level files plus the directories `dungeons/` 37, `skilling_dungeons/` 10,
    `skills/` 8, `recipes/` 6, `trade_routes/` 6)
- **Kind:** data model + JSON content + repository logic (loader).
- **Purpose:** every static rule table of the game (items, enemies, dungeons, recipes, quests, pets, town,
  seasonal events, ...) lives in JSON assets. This unit turns them into typed objects once and hands them to the
  simulators, repositories and ViewModels.
- **Behaviour:**
  1. **Json configuration** (`AppModule.kt:24-29`): `ignoreUnknownKeys = true`, `isLenient = true`,
     `coerceInputValues = true`, `encodeDefaults = true`. The same shared instance is injected into
     `GameDataRepository` (`GameDataRepository.kt:63-66`) and is also used for Room JSON columns. Effect on content:
     unknown keys are skipped (many files carry `"comment"` keys, e.g. 68 in `raid_bosses.json`); a key that is
     absent *and* has no Kotlin default still throws `MissingFieldException` (so Android already rejects missing
     required keys; the roadmap wording "silently defaulting" is only true for explicit `null`, see Deviations);
     an explicit `null` or an unknown enum value on a property that has a default is replaced by the default;
     `isLenient` additionally accepts unquoted strings and quoted numbers.
  2. **Lazy singleton cache**: each table is a `by lazy` property parsed on first access with
     `json.decodeFromString<T>(loadAsset(path))` (`GameDataRepository.kt:71-75`). A parse error therefore surfaces
     at first use, inside whatever screen or worker touched the table first, not at start-up.
  3. **Three container shapes**: (a) one file = `Map<String, T>` keyed by the item/entity key (most files);
     (b) one file = `List<T>` (`daily_quests`, `weekly_quests`, `guild_daily_quests`, `mercenaries`, `blessings`,
     `thieving_npcs`, `prestige_paths`), the last two re-indexed with `associateBy` (`GameDataRepository.kt:257-259`,
     `:366-368`); (c) one file = one object (`pet_arena`, `house_tiles`, `marketplace` as a map of categories).
  4. **Directory families** are enumerated with `context.assets.list(dir).filter { endsWith(".json") }` and
     re-keyed by the *inner* `name` field, not the file name (`dungeons` `:103-111`, `skillingDungeons` `:114-122`,
     `skills` `:165-173`); `trade_routes` is a list sorted by `levelRequired` (`:355-361`). `associate` is last-wins,
     so a duplicate `name` silently replaces an entry. Order is whatever `AssetManager.list` returns (unverified).
  5. **Post-load fix-ups and joins** in the repository: `spells` get `name = key` injected
     (`GameDataRepository.kt:334-337`); `enemyLocations` joins dungeon spawns with *localized* dungeon names
     (`:90-98`, uses `GameStrings`); `expeditionLockedDungeons` = `skillingDungeons.unlockDungeon` set (`:125-127`);
     `foodHealValues` from cooking recipes with `healingValue > 0` (`:348-351`); `potionEffects` with the
     `enhanced_<key>` doubling rule `max((v*2.0).toInt(), v+1)` (`:262-268`); `fishingLevelForCooking` (`:236-239`);
     `usefulItemKeys`, the "not junk" item set built from ~25 tables (`:383-415`); `seasonalEventRun` delegates to
     `SeasonalCalendar` (`:159-160`). `officialThemes` (`:372-374`) loads `official_themes.json` (out of scope).
  6. **Cross-references are not validated anywhere at runtime.** A dangling key (dungeon spawn to a missing enemy,
     recipe material that is no item) is found only by the player hitting it, or by a few ad-hoc unit tests that
     read the raw JSON: `BossEnemyKeyCollisionTest` (enemy keys vs raid-boss ids, issue #1313) and
     `GuildQuestStringCoverageTest` (guild quest ids vs string resources, issue #1714).
  7. **`xp_table.json` is not loaded by anything.** `XpTable` computes the table from a formula
     (`app/src/main/kotlin/com/fantasyidler/simulator/XpTable.kt:17-33`); the file only appears in a comment.
- **Inputs / data:** the JSON files below. There is **no master item table**: `items.json` is a
  `Map<String, List<String>>` of category lists (`ores`, `bars`, `gems`, `jewelry`, `weapons`, `armor`, `tools`,
  `logs`, `fish`, `meats`, `arrows`, `arrow_components`, `drops`, `runes`, `magic_staves`, `elder_materials`) and an
  item "exists" if some table names it. Skill ids come from the Kotlin constant `Skills.ALL` (23 skills), while
  `skills/*.json` covers only 8 of them.
- **State & side effects:** none. Read-only after load. No Room, no `PlayerFlags`.
- **Callers:** `GameDataRepository` is injected into 70 files: about 22 repositories (`PlayerRepository`,
  `SessionRepository`, `QuestRepository`, `GuildRepository`, `SeasonalEventRepository`, `TownRepository`,
  `HouseRepository`, `FarmingRepository`, `PetArenaRepository`, ...), `util/ToolEfficiency.kt` (3 uses), about 30
  ViewModels (`HomeViewModel` 5 uses, `CombatViewModel`, `SkillsViewModel`, `CraftingViewModel`, `ShopViewModel`,
  `InventoryViewModel`, ...), `DungeonPreviewXp.kt`, `WorkerQueuedSessionStarter`, `QueuedSessionStarter`; plus
  `CarnivalRepository` for `carnival_prizes.json`. Simulators receive the data classes as parameters
  (e.g. `SkillSimulator.kt:188`, `:250` take `GatheringSkillData`). Trigger: first access, mostly UI open or
  session start/collect.
- **Platform coupling:** `Context.assets` (read + directory listing), Hilt `@Singleton`/`@Inject`,
  `kotlinx.serialization` annotations, `JsonPrimitive` in `MarketplaceItem.stock`
  (`MarketplaceData.kt:26`), `GameStrings` in `enemyLocations`.

### File families, Kotlin types, fields

JSON keys are snake_case. "Req" = no Kotlin default (missing key throws). "Opt" = Kotlin default or `?`. Kotlin
property names are camelCase of the JSON key unless noted. Line ranges are in `data/json/<file>`.

| File(s) | Container | Kotlin type (lines) | Req | Opt (default) |
|---|---|---|---|---|
| `items.json` | object of lists | `Map<String, List<String>>` (`GameDataRepository.kt:217-219`) | all lists of item keys | n/a |
| `ores.json` | map by ore key | `OreData` (GatheringData 10-16) | display_name, level_required, xp_per_ore, time_per_ore | none |
| `trees.json` | map by tree key | `TreeData` (22-30) | display_name, log_name, log_display_name, level_required, xp_per_log, time_per_log | none |
| `gems.json` | map by gem key | `GemData` (36-42) | display_name, description, drop_rate (f64), rarity | none |
| `fish.json` | map by raw-fish key | `FishData` (88-94) | display_name, level_required, xp_per_catch, time_per_catch | none |
| `logs.json` | map by log key | `LogData` (100-106) | display_name, level_required, xp_per_log | time_per_log (1) |
| `agility_courses.json` | map | `AgilityCourseData` (75-82) | name, display_name, level_required, xp_per_success | description ("") |
| `skills/{mining,woodcutting,fishing,firemaking,runecrafting}.json` | 1 object per file | `GatheringSkillData` (49-59), `XpRange` (61-62), `SkillDropEntry` (65-69) | name, display_name, description; XpRange min,max; entry item, chance | max_level (99), xp_ranges ({}), drop_tables ({}) |
| `skills/{agility,crafting,farming}.json` (and all 8 via the dir loader) | 1 object per file | `SkillData` (SkillData 6-12) | name, display_name, description | max_level (99) |
| `dungeons/*.json` (37) | 1 object per file | `DungeonData` (DungeonData 6-24), `EnemySpawn` (32-36), `DungeonRareDrop` (26-30) | name, display_name, description, recommended_level, encounter_rate (f64), enemy_spawns[]{enemy, weight}; rare drop item, chance | lore_unlock_only (false), rare_drops ([]), safe_zone (false), lore_hint (null), event_key (null) |
| `skilling_dungeons/*.json` (10) | 1 object per file | `SkillingDungeonData` (SkillingDungeonData 6-27) | name, display_name, description, skill, level_required, xp_ranges, drop_tables, note_texts[], unlock_dungeon, unlock_message | requires_previous_unlock (null), note_chance_per_frame (0.015), note_threshold (5) |
| `enemies.json` | map by enemy key | `EnemyData` (EnemyData 6-17), `EnemyCombatStats` (19-26), `EnemyDefensiveStats` (28-34), `DropEntry` (36-42), `AlwaysDrop` (44-48) | name, display_name, hp, combat_stats{5 ints}, defensive_stats{4 ints}, xp_drops{skill: int}; drop entry item, chance, quantity_min, quantity_max; always-drop item, quantity | drop_table ([]), always_drops ([]), tags ([]) |
| `raid_bosses.json` | map by boss id | `BossData` (BossData 6-34), `BossCombatStats` (36-43), `BossDefensiveStats` (45-51), `BossCommonLoot` (53-58), `BossLootRange` (60-64), `BossRareDrop` (66-70), `BossPet` (72-78) | id, display_name, emoji, description, combat_level_required, duration_minutes, hp, combat_stats, defensive_stats, xp_rewards, common_loot{coins_min, coins_max, items{key:{min,max}}}, rare_drops[]{item, chance}; pet{id, display_name, emoji, chance} when present | pet (null), tags ([]), event_key (null), requires_monument/requires_dock/requires_story (false), total_level_required (0), raid (false); combat_stats: attack/strength/defense_level (1), attack/strength_bonus (0); defensive_stats: 4 x (0) |
| `mercenaries.json` | list | `MercenaryData` (MercenaryData 13-29) | id, display_name, emoji, tier, combat_style, attack/strength/defense_level, hp, attack/strength_bonus, hire_cost (i64) | none |
| `pets.json` | map by pet id | `PetData` (PetData 6-23) | id, display_name, emoji, description, source, effect_type, boosted_skill, boost_percent | battle_type ("melee"), rarity ("common"), base_attack/defense/hp (64) |
| `pet_arena.json` | 1 object | `PetArenaData` (PetArenaData 7-17), `ArenaCreature` (54-62), `ArenaZone` (64-76), `ArenaLoot` (78-84), `ArenaTrainer` (86-97), `ArenaTreat` (45-52), `ArenaUltimate` (19-43) | creature: id, emoji, battle_type, base_attack/defense/hp; zone: id, emoji, level_min, level_max, creatures[]; loot: item, chance; trainer: id, emoji, badge_emoji, level, team[]; treat: heal (f64), well_fed; ultimate: id, emoji, level, attack, defense, max_hp, phases[], phase_turns, attacks_per_turn, area_every, area_factor, enrage_turn, enrage_multiplier, pet_drop, pet_chance | top level: creatures ({}), zones ([]), trainers ([]), treats ({}), ultimate (null); zone: badges_required (0), strength (null), loot ([]); loot qty min/max (1); trainer reward_coins (0), reward_items ({}); ultimate: team_size (8), xp_each (0), loot ([]) |
| `bones.json` | map by bone key | `BoneData` (BoneData 6-14) | name, display_name, description, xp_per_bone (f64) | time_per_bone (60), is_ash (false) |
| `runes.json` | map by rune key | `RuneData` (RuneData 6-14) | display_name, level_required, essence_cost, xp_per_rune (f64), time_per_rune | description ("") |
| `spells.json` | map by spell key | `SpellData` (SpellData 6-16) | display_name, rune_type, magic_level_required, max_hit, rune_cost | name (""; injected from key at load, `GameDataRepository.kt:334-337`), description ("") |
| `blessings.json` | list | `BlessingData` (BlessingData 6-17), enum `BlessingType {XP, DEFENSE, COINS}` | key, prayer_level_required, type, magnitude (f32) | none |
| `equipment.json` | map by item key | `EquipmentData` (EquipmentData 6-40), `HeirloomBase` (43-54) | name, display_name, slot | combat_style (null), description (""), attack/strength/defense_bonus (0), ranged_attack/ranged_strength/magic_attack/magic_damage_bonus (null), requirements ({}), infinite_runes (null), attack_speed (null), 9 x `*_efficiency` f32 (null), cape_skill (null), cape_bonus (0), two_handed (false), heirloom_skill (null), heirloom_base (null); HeirloomBase: 7 stat ints (0), efficiency (1.0) |
| `recipes/smithing.json` | map by output key | `SmithingRecipe` (RecipeData 7-16) | type, display_name, level_required, materials{item:n}, output_quantity, xp_per_item (f64), time_per_item | none |
| `recipes/cooking.json` | map by recipe key | `CookingRecipe` (18-28) | raw_item, cooked_item, display_name, level_required, xp_per_item, healing_value, time_per_item | none |
| `recipes/fletching.json` | map by output key | `FletchingRecipe` (30-45) | item_name, display_name, type, level_required, xp_per_item, materials, output_quantity, time_per_batch | damage/attack_bonus/strength_bonus (null), requirements ({}) |
| `recipes/crafting.json` | map | `CraftingRecipe` (47-57) | same as smithing | none |
| `recipes/construction.json` | map | `ConstructionRecipe` (59-68) | like smithing minus `type` | none |
| `recipes/herblore.json` | map by potion key | `HerbloreRecipe` (HerbloreData 6-15) | display_name, level_required, materials, xp_per_item (f64), effects{stat:int} | output_quantity (1), time_per_item (120) |
| `thieving_npcs.json` | list | `ThievingNpcData` (ThievingNpcData 14-23), `ThievingLootEntry` (6-12) | key, display_name, level_required, base_xp, coins_min, coins_max; loot item, chance | loot_table ([]), min_qty/max_qty (1) |
| `crops.json` | map by crop id | `CropData` (CropData 6-21) | id, display_name, emoji, seed_name, growth_time_hours, `farming_level_required` (Kotlin property `levelRequired`), planting_xp, harvest_xp, yield_min, yield_max | seed_cost (0) |
| `marketplace.json` | map category -> category | `MarketplaceCategory` (MarketplaceData 10-15), `MarketplaceItem` (17-31) | category_name, description, items{key: item}; item: display_name, description, price, stock (string `"unlimited"` or a number, `JsonPrimitive`) | mercantile_level_required (0) |
| `buildings.json` | map by building key | `TownBuildingData` (TownBuildingData 6-10), `TownBuildingTierData` (12-18) | key, tiers[]{construction_level_required, coin_cost (i64), materials, bonuses{name: f64}} | none |
| `house_tiles.json` | 1 object | `HouseTilesData` (HouseTilesData 55-65), `HouseTileDef` (16-44), `HouseSpriteRect` (7-13), `HouseCostTier` (47-53) | sprite rect x, y, w, h; item x, y, w, h | structural ({}), grounds ({}), items ({}), rooms ([]), expansion ([]); item: footprint_w/h (1), wall_mounted (false), anchor ("center"), rotates_to (null), hidden (false), name_key (null), table_only (false), category ("furniture"), level_required (1), coin_cost (0), materials ({}), xp (0); cost tier: level (1), coins (0), materials ({}), xp (0) |
| `trade_routes/*.json` (6) | 1 object per file | `TradeRouteData` (TradeRouteData 6-15), `CoinRange` (17-18) | id, display_name, description, level_required, coin_cost, xp_ranges{level:{min,max}}, coin_ranges{level:{min,max}} | none |
| `slayer_tasks.json` | map by enemy key | `SlayerTaskData` (SlayerTaskData 6-12) | min_kills, max_kills, slayer_level, xp_per_kill | none |
| `quests.json` | map by quest id | `QuestData` (QuestData 6-20), `QuestRewards` (22-27) | id, name, skill, tier, type, target, amount, description, rewards | requires_previous (null), requires_dungeon_unlock (null); rewards: coins (0), xp (0), items ({}) |
| `daily_quests.json` | list | `DailyQuestTemplate` (DailyQuestData 6-16) | id, display_name, skill, type, target, amount, description | level_required (1) |
| `weekly_quests.json` | list | `WeeklyQuestTemplate` (WeeklyQuestData 6-16) | same as daily | level_required (1) |
| `guild_quests.json` | map by quest id | `GuildQuestData` (GuildQuestData 6-17), `GuildQuestRewards` (19-26) | id, guild, guild_level_required, name, type, target, amount, description, rewards | rewards: coins (0), xp (0), xp_skill (""), items ({}), reputation (0) |
| `guild_daily_quests.json` | list | `GuildDailyTemplate` (GuildDailyData 6-18) | id, guild, guild_level_min, guild_level_max, name, type, target, amount, description, rewards | as guild rewards |
| `seasonal_events.json` | map by series id | `SeasonalEventData` (SeasonalEventData 12-49), `SeasonalBountyTaskData` (56-67), `SeasonalMinigameConfig` (84-99), `SeasonalRewardTierData` (106-115), `NightMarketOfferData` (122-130) | id, display_name, season, token_goal, pillars[], banner_text; bounty id, type, target, amount, display_name, hint; minigame id, display_name, rounds, hole_count, hits_required, visible_ms, cooldown_ms; tier tokens, description; offer id, display_name, coin_cost | first_year (2026), icon_emoji ("🎯"), bounty_tasks ([]), bounty_rotation_ms (3,600,000), expedition_dungeon_key (null), expedition_dungeon_keys ([]), boss_key (null), minigame (null), reward_tiers ([]), night_market ([]), banner_icon (null); bounty skill (null); minigame visible_ms_easy/cooldown_ms_easy (= normal), emoji ("🔥"), type ("whack"); tier coins (0), items ({}), pet_id (null), xp_boost (false); offer limit (null), items ({}), effect (null). `@Transient` series/year/startMs/endMs are runtime-only (filled by `SeasonalCalendar`) |
| `prestige_paths.json` | list | `PrestigeSkillTreeData` (PrestigeData 50-54), `PrestigePathData` (42-48), `PrestigeNodeData` (29-39) | skill, paths[]{key, nodes[]{id, cost, effect}} | path auto (false); node value (0.0), races (null), unlock (null) |
| `tower.json` | single object | `TowerData`, `TowerLevelRule`, `TowerTier`, `TowerScalingData` (new, no Android file: the data is `TowerScaling.kt:14-33` and `QueuedSessionStarter.kt:1315-1322`) | encounter_rate, recommended_level{per_floor, cap}, tiers[]{from_floor, enemy_spawns[]}, scaling{start_floor, end_floor, hp_extra, stat_extra} | none |
| `equipment_sets.json` | map by set key | `EquipmentSetData`, `SetSelector`, `SetStacking`, `BonusThreshold` (new, no Android file; specified in `docs/design/equipment-modifiers-and-sets.md`) | name (text key), selector{items xor tags}, thresholds[]{pieces, modifiers[]} | requires (always), stacking (cumulative) |
| `carnival_prizes.json` | map by prize key | `CarnivalPrize` (CarnivalPrize 6-15), loaded by `CarnivalRepository.kt:16-18` | key, display_name, description, ticket_cost, type ("equipment" / "pet" / "xp_lamp") | xp_amount (0, i64), requirements ({}) |
| `xp_table.json` | object | none (unused, see Behaviour 7) | n/a | n/a |
| `official_themes.json` | map | `ThemeData` | out of scope (presentation, client-only) | n/a |

## Proposal

- **Target:** `if-content` (`sdk/crates/if-content/`), modules `ids`, `types/*` (one file per family above, named like
  the Kotlin files), `content` (the `Content` container and index tables), `load` (parse + source abstraction),
  `validate` (cross-reference pass), `error`. No rules and no dependency on `if-core`; the mapping table in
  `docs/sdk/crate-layout.md` (`data/json/*` -> `if-content`) fits unchanged.
- **Replaces:**
  - **Adoption step:** step 2 of the Android adoption path (`docs/sdk/bindings.md`, "Content: `GameDataRepository`
    read through the SDK; the JSON assets disappear from the Android repo"). Roadmap phase 0 delivers the Rust side
    (all files load and validate in CI); phase 6 delivers `if-ffi`. Before step 2 the SDK needs: `if-content` with
    `validate()` clean over the pinned content, the `ContentHandle` object and the record mirrors in `if-ffi`, and a
    sync/CI-diff process for `sdk/content/` (`docs/sdk/content-and-text.md`). Step 1 (simulators) can ship earlier
    because the simulators take their data as DTO parameters; until step 2, Android keeps parsing its own JSON and
    the SDK parses a byte-identical copy.
  - **Removed from Android:**
    - Deleted: `app/src/main/kotlin/com/fantasyidler/data/json/*.kt` except `ThemeData.kt` (31 files). Their
      generated replacements keep the same class names; a package-level `typealias` file in
      `com.fantasyidler.data.json` can keep imports stable until call sites are cleaned up.
    - Shrunk to a thin wrapper: `GameDataRepository.kt:68-374` (every `by lazy { asset(...) }` table and the
      directory enumerations at `:103-122`, `:165-173`, `:355-361`) becomes one `ContentHandle` field plus
      delegating getters; `loadAsset` (`:71-72`) stays only for `official_themes.json`.
    - Deleted, with a generic replacement in the SDK: the `spells` name injection (`:334-337`) and the
      `associateBy` re-indexing (`:257-259`, `:366-368`).
    - Moved: the pure joins `expeditionLockedDungeons` (`:125-127`), `foodHealValues` (`:348-351`) and the
      id-level part of `enemyLocations` (`:90-98`) become `Content` index tables. `potionEffects` (`:262-268`),
      `fishingLevelForCooking` (`:236-239`) and `usefulItemKeys` (`:383-415`) are rules or policy, not content
      shape, and move with their own domain proposals (herblore, cooking quests, shop/junk selling); until then
      they stay in Kotlin on top of the SDK-provided tables.
    - `AppModule.kt:24-29` stays (Room JSON columns still need it until step 4) but is no longer used for content.
    - JSON assets that move to SDK content (`sdk/content/`, same layout, keys and values): everything under
      `app/src/main/assets/data/` except `official_themes.json`. `xp_table.json` is not moved into `Content` (it is
      unused); it stays in the SDK repo only as a test fixture next to the formula (`XpTable.kt:17-33`).
  - **Stays in Android:** Hilt wiring and the `GameDataRepository` class shell (constructor, `@Singleton`);
    `GameStrings`-based localisation and the localized sort of `enemyLocations` (it maps SDK dungeon ids to display
    names and sorts them); `official_themes.json` and `ThemeData`/`ThemeRepository` (assets remain in the APK);
    sprites and drawable names (`banner_icon`, `emoji` fields are data the SDK passes through, never interprets);
    `SeasonalCalendar` stamping of runs until the seasonal domain moves (it fills the `@Transient` fields that the
    SDK types deliberately do not have).
  - **Kotlin-facing surface:** coarse, read-only, immutable. One UniFFI `Object` per loaded content set; tables are
    returned as **ordered lists of keyed entries** (UniFFI `Map` order is not guaranteed to survive; Android code
    iterates `.values` for display order, e.g. `CarnivalViewModel.kt:104`). Record field types are `i32`/`i64`/`f32`/
    `f64`/`bool`/`String`/`Option` so the generated Kotlin has `Int`/`Long`/`Float`/`Double` (UniFFI maps unsigned
    types to Kotlin `UInt`/`ULong`, which would break every call site). Defaulted fields carry
    `#[uniffi(default = ...)]` so tests that construct `EquipmentData(...)`/`HeirloomBase(attackBonus = 9, ...)` with
    named arguments (`HeirloomStatsTest.kt:22`, `:31`) keep compiling.

```kotlin
// Generated by UniFFI (package uniffi.if_ffi); records mirror the Kotlin data classes of the same names.
data class EnemyData(
    val name: String, val displayName: String, val hp: Int,
    val combatStats: EnemyCombatStats, val defensiveStats: EnemyDefensiveStats,
    val xpDrops: Map<String, Int>,                       // small, order irrelevant
    val dropTable: List<DropEntry> = listOf(), val alwaysDrops: List<AlwaysDrop> = listOf(),
    val tags: List<String> = listOf(),
)
data class Keyed<T>(val key: String, val value: T)       // UniFFI has no generics: one record per table, e.g. KeyedEnemy

sealed class ContentException : Exception() {            // LoadError
    class Parse(val file: String, val line: UInt, val column: UInt, val reason: String) : ContentException()
    class MissingFile(val file: String) : ContentException()
    class DuplicateKey(val file: String, val key: String) : ContentException()
    class Invalid(val issues: List<ContentIssue>) : ContentException()
}
data class ContentIssue(val rule: String, val file: String, val key: String, val field: String,
                        val target: String?, val message: String, val isError: Boolean)

class ContentHandle private constructor() {              // UniFFI Object; immutable, thread-safe
    companion object { fun embedded(): ContentHandle }   // throws ContentException
    fun contentVersion(): String
    fun validate(): List<ContentIssue>                   // CI/debug only
    fun enemies(): List<KeyedEnemy>                      // ordered as in the file
    fun dungeons(): List<DungeonData>                    // sorted by file name
    fun enemyLocationIds(): Map<String, List<String>>    // enemy key -> dungeon keys (unsorted by display name)
    fun expeditionLockedDungeons(): Set<String>
    fun foodHealValues(): Map<String, Int>
    // ... one accessor per table in the families above (about 35)
}
```

  - **Call-site changes:** `GameDataRepository` keeps its public property names, so the ~70 injecting classes do not
    change in step 2: each property becomes `by lazy { handle.enemies().associate { it.key to it.value } }` (a
    `LinkedHashMap`, so iteration order is preserved). Exceptions to that rule:
    - `CropData.levelRequired` (`CropData.kt:14`) is `farmingLevelRequired` in the generated record; add an
      extension property `val CropData.levelRequired` and `growthTimeMs` (`CropData.kt:20`) in the wrapper layer.
    - `MarketplaceItem.isUnlimited` / `stockCount` (`MarketplaceData.kt:29-30`) become `Stock` enum/`UInt?`-free
      accessors (`stock: Stock` with `Unlimited` / `Limited(count)`): callers in `ShopViewModel` and the marketplace
      screen switch to the enum (unverified which files).
    - `SeasonalEventData.isActiveAt` / `expeditionKeys()` (`SeasonalEventData.kt:45-48`) and the `@Transient`
      series/year/startMs/endMs fields: `SeasonalCalendar` keeps its own `SeasonalRun` Kotlin class wrapping the
      template record until the seasonal domain moves; `SeasonalCalendarTest.kt:24` decodes into `SeasonalEventData`
      and must be rewritten to take the template from `ContentHandle`.
    - `SpellData.name` is no longer a field; the key is the entry key (`Keyed<SpellData>`).
    - `CarnivalRepository.kt:16-18` stops calling `loadAsset("data/carnival_prizes.json")` and uses
      `handle.carnivalPrizes()`.
    - Simulators that take data classes as parameters (`SkillSimulator.kt:188`, `:250`, `ToolEfficiency.kt`) are
      unaffected as long as the generated record names equal the old class names (typealias file).
    - Tests that read `src/main/assets/data/*.json` directly (`BossEnemyKeyCollisionTest.kt:15-17`,
      `GuildQuestStringCoverageTest.kt:18-22`, `SeasonalCalendarTest.kt:20-24`, `LightArmorTest.kt:26`,
      `PetBattleTest.kt:26`, `HiddenAchievementFeasibilityTest.kt:23`, `CombatSimulatorTest.kt:204`,
      `PetBattleReplayTest.kt:18`) lose their file once the assets move; they read from a Gradle-synced copy of
      `sdk/content/` or use `ContentHandle.embedded()`.
  - **Behaviour change for players:** none intended: the same values reach the same code. Visible only if the
    validation pass finds a latent content bug that is then fixed in the SDK copy (a dangling reference becoming a
    working item). Display order of directory families (dungeons, skills, skilling dungeons) may differ if
    `AssetManager.list` order differs from the SDK's file-name sort (unverified; Android UIs mostly sort by
    `recommendedLevel`/`levelRequired`, check each list screen at integration).
  - **Data migration:** none for Room or saves: content is static and saves store only keys. Constraint on the SDK
    copy: **no key is renamed or removed** while Android saves exist (saves reference item, enemy, dungeon, quest,
    pet and building keys; `PlayerFlags.enemyKills` shares the enemy/boss key namespace). `import_android_export`
    does not need this unit, but its key checks are written against `Content` (an unknown key in an import is a
    content-version issue, see `docs/sdk/persistence.md`).

- **Shape:** one Rust struct per Kotlin class, same name, JSON-named fields (snake_case, so no `#[serde(rename)]`
  is needed; the one Kotlin-side rename is `farming_level_required`). Integer widths follow Kotlin
  (`Int` -> `i32`, `Long` -> `i64`, `Float` -> `f32`, `Double` -> `f64`) so the FFI mirror is lossless and call sites
  keep `Int`; range checks are validator rules, not types. Unknown keys are ignored (no `deny_unknown_fields`).
  Defaults are the Kotlin defaults, spelled out with `#[serde(default = "...")]`.

```rust
// if-content/src/ids.rs  (final representation still open: Arc<str> newtypes vs interned u32, roadmap open question 3)
pub struct ItemId(pub Arc<str>);   // also EnemyId, DungeonId, SkillId, QuestId, PetId, BuildingId, RuneId, RecipeId, ...

// if-content/src/types/dungeon.rs
#[derive(Debug, Clone, serde::Deserialize)]
pub struct DungeonData {
    pub name: String,
    pub display_name: String,
    pub description: String,
    pub recommended_level: i32,
    pub encounter_rate: f64,
    pub enemy_spawns: Vec<EnemySpawn>,
    #[serde(default)] pub lore_unlock_only: bool,
    #[serde(default)] pub rare_drops: Vec<DungeonRareDrop>,
    #[serde(default)] pub safe_zone: bool,
    #[serde(default)] pub lore_hint: Option<String>,
    #[serde(default)] pub event_key: Option<String>,
}

// if-content/src/types/marketplace.rs: stock is a typed value, not a JsonPrimitive
#[derive(Debug, Clone, PartialEq)]
pub enum Stock { Unlimited, Limited(i32) }   // custom Deserialize: "unlimited" | number | numeric string

// if-content/src/table.rs: insertion-ordered map (file order), unique keys enforced at load
pub struct Table<V> { /* IndexMap<String, V> */ }
impl<V> Table<V> {
    pub fn get(&self, key: &str) -> Option<&V>;
    pub fn iter(&self) -> impl Iterator<Item = (&str, &V)>;
    pub fn contains(&self, key: &str) -> bool;
}

// if-content/src/content.rs
pub struct Content {
    pub items: Table<Vec<String>>,                    // items.json categories
    pub ores: Table<OreData>,   pub trees: Table<TreeData>,   pub gems: Table<GemData>,
    pub fish: Table<FishData>,  pub logs: Table<LogData>,     pub agility_courses: Table<AgilityCourseData>,
    pub skills: Table<SkillData>,                     // skills/*.json keyed by `name`
    pub gathering_skills: Table<GatheringSkillData>,  // the files that carry xp_ranges / drop_tables
    pub dungeons: Table<DungeonData>,                 // dungeons/*.json keyed by `name` (== file stem)
    pub skilling_dungeons: Table<SkillingDungeonData>,
    pub enemies: Table<EnemyData>,   pub bosses: Table<BossData>,   pub mercenaries: Table<MercenaryData>,
    pub pets: Table<PetData>,        pub pet_arena: PetArenaData,
    pub bones: Table<BoneData>,      pub runes: Table<RuneData>,    pub spells: Table<SpellData>,
    pub blessings: Table<BlessingData>,                // keyed by `key`
    pub equipment: Table<EquipmentData>,
    pub smithing: Table<SmithingRecipe>,  pub cooking: Table<CookingRecipe>,   pub fletching: Table<FletchingRecipe>,
    pub crafting: Table<CraftingRecipe>,  pub construction: Table<ConstructionRecipe>, pub herblore: Table<HerbloreRecipe>,
    pub thieving_npcs: Table<ThievingNpcData>, pub crops: Table<CropData>,
    pub marketplace: Table<MarketplaceCategory>,
    pub buildings: Table<TownBuildingData>,    pub house_tiles: HouseTilesData,
    pub trade_routes: Vec<TradeRouteData>,             // stable-sorted by level_required
    pub slayer_tasks: Table<SlayerTaskData>,
    pub quests: Table<QuestData>,  pub daily_quests: Table<DailyQuestTemplate>, pub weekly_quests: Table<WeeklyQuestTemplate>,
    pub guild_quests: Table<GuildQuestData>, pub guild_dailies: Table<GuildDailyTemplate>,
    pub seasonal_events: Table<SeasonalEventData>,
    pub prestige_trees: Table<PrestigeSkillTreeData>,  // keyed by `skill`
    pub carnival_prizes: Table<CarnivalPrize>,
    pub index: ContentIndex,                           // derived joins, built once at load
    version: ContentVersion,
}

pub struct ContentIndex {
    pub enemy_dungeons: BTreeMap<String, Vec<String>>, // enemy key -> dungeon keys (Android enemyLocations, ids only)
    pub expedition_locked_dungeons: BTreeSet<String>,
    pub food_heal: BTreeMap<String, i32>,              // cooked item -> hp, healing_value > 0 only
    pub item_universe: BTreeSet<String>,               // every key some table defines (see rule V00)
}

// Loading: no std::fs in the crate core (crate-layout constraint), so the source is a port.
pub trait ContentSource {
    fn read(&self, path: &str) -> Result<Vec<u8>, LoadError>;           // "enemies.json", "dungeons/goblin_cave.json"
    fn list(&self, dir: &str) -> Result<Vec<String>, LoadError>;        // file names, any order
}
impl Content {
    pub fn from_source(src: &dyn ContentSource) -> Result<Content, LoadError>;
    #[cfg(feature = "embedded-content")] pub fn embedded() -> Result<Arc<Content>, LoadError>;
    #[cfg(feature = "fs")]               pub fn from_dir(path: &std::path::Path) -> Result<Arc<Content>, LoadError>;
    pub fn validate(&self) -> ValidationReport;
    pub fn version(&self) -> &ContentVersion;
}

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    Parse { file: String, line: usize, column: usize, message: String },
    MissingFile { file: String },
    DuplicateKey { file: String, key: String },          // duplicate map key or duplicate inner `name`/`id` in a directory family
    Io { file: String, message: String },
}
pub struct ValidationReport { pub errors: Vec<ContentIssue>, pub warnings: Vec<ContentIssue> }
pub struct ContentIssue { pub rule: &'static str, pub file: String, pub key: String, pub field: String, pub target: Option<String>, pub message: String }
```

- **Engine integration:** none. `Content` is immutable and shared as `Arc<Content>` (`docs/sdk/content-and-text.md`);
  `Engine::new` takes it as a constructor argument. No commands, events or views. `ContentVersion` (a hash over
  the sorted file bytes, plus an optional human label from `sdk/content/VERSION`) is read by `if-save` for the
  snapshot's `content_version`.
- **Content:** the Android JSON, schema **unchanged** (same files, keys, nesting), copied to `sdk/content/`:
  `official_themes.json` excluded, `xp_table.json` kept only as a fixture. Embedded through `rust-embed`/`include_dir!`
  behind `embedded-content`. Directory families are discovered through `ContentSource::list`, filtered to `.json`,
  and sorted by file name.
  **Cross-reference pass `Content::validate()`** (errors unless marked *warn*; every issue names `file`, `key`,
  `field` and the unresolved `target`, e.g. `dungeons/ancient_forge.json: key "ancient_forge": enemy_spawns[3].enemy
  "obsidian_golem" not found in enemies.json`):

  | Rule | Check |
  |---|---|
  | V00 universes | `item_universe` = items.json lists, equipment keys, all recipe output keys, cooking `raw_item`/`cooked_item`, ores, `trees.log_name`, logs, fish, gems, bones, runes, crop `id` and `seed_name`, marketplace item keys, carnival prize keys, herblore keys and their `enhanced_<key>` variants, `coins`. `SkillId` set = the 23 `Skills.ALL` constants (`PlayerModels.kt:781-821`, to be a constant list in `if-content`) plus the pseudo-key `combat`. Completeness of the item universe is unverified: the first run lists dangling keys; each is fixed in the SDK copy or added to items.json, never silenced. |
  | V01 keys | Map key == inner `name`/`id`/`key` for `enemies`, `raid_bosses`, `bones`, `equipment`, `pets`, `crops`, `quests`, `guild_quests`, `seasonal_events`, `carnival_prizes`, `agility_courses`, pet-arena creatures; dungeon, skilling dungeon, skill and trade-route inner id == file stem; no duplicates within or across the lists in `thieving_npcs`, `blessings`, `mercenaries`, the daily/weekly/guild-daily pools, `prestige_paths` (`skill`), node ids across the whole prestige file. |
  | V02 dungeons | `enemy_spawns[].enemy` -> `enemies.json`; list not empty; `weight` >= 1; `rare_drops[].item` -> item universe, `chance` in (0, 1]; `event_key` -> `seasonal_events.json` key; `encounter_rate` in (0, 1]; `recommended_level` >= 1. *warn*: `lore_unlock_only` dungeon that no skilling dungeon (`unlock_dungeon`) or event expedition refers to. |
  | V03 skilling dungeons | `skill` in {mining, woodcutting, fishing}; `unlock_dungeon` and `requires_previous_unlock` -> `dungeons/` key; `drop_tables[*][].item` -> item universe, `chance` in (0, 1]; `xp_ranges`/`drop_tables` keys parse as positive integers, `min` <= `max`; `note_texts.len()` >= `note_threshold`. *warn*: smallest threshold greater than `level_required`; the two threshold key sets differ. |
  | V04 gathering | `skills/*.json`: `name` -> `SkillId`, drop-table items -> item universe, thresholds as V03; `trees.log_name` -> `logs.json` key; `ores`, `fish`, `gems`, `logs`, `bones`, `runes` keys -> item universe; `spells.rune_type` -> `runes.json`; `rune_essence` exists. *warn*: a drop table whose chances do not sum to 1.0 (+-0.01). |
  | V05 enemies | `drop_table[].item`, `always_drops[].item` -> item universe; `chance` in (0, 1]; `quantity_min` <= `quantity_max`; `xp_drops` keys -> `SkillId`. `tags` values are collected into a vocabulary list (what Android code matches on is unverified). |
  | V06 bosses | `common_loot.items` keys and `rare_drops[].item` -> item universe; `coins_min` <= `coins_max`; `pet.id` -> `pets.json`; `event_key` -> `seasonal_events.json`; `xp_rewards` keys -> `SkillId`; **boss ids disjoint from enemy keys** (replaces `BossEnemyKeyCollisionTest`). |
  | V07 pets and arena | `pets.boosted_skill` -> `SkillId` or `combat`; `battle_type` in {melee, ranged, magic}; arena `zones[].creatures`, `trainers[].team` -> `creatures`; zone/trainer loot and `reward_items` and `ultimate.loot` items -> item universe; `treats` keys -> item universe and cooking `cooked_item`; `ultimate.pet_drop` -> `pets.json`; `ultimate.phases` in the battle types; `level_min` <= `level_max`; `team_size` >= 1. |
  | V08 equipment | `requirements` keys, `cape_skill`, `heirloom_skill` -> `SkillId`; `infinite_runes` -> `runes.json` (value semantics unverified); `heirloom_base` present iff `heirloom_skill` present; an heirloom tool has exactly one `*_efficiency` field; `slot` is the closed `EquipSlot` enum (19 values; an unknown slot is a load error, decided 2026-12-06); `combat_style` is the closed `CombatStyle` enum (attack, strength, ranged, magic; an unknown value is a load error, decided 2026-12-06); mercenaries have their own closed `MercenaryStyle` (melee, ranged, magic). |
  | V09 recipes | `materials` keys -> item universe; cooking `raw_item`/`cooked_item` -> item universe; fletching/crafting/smithing/construction `requirements` keys -> `SkillId`; `output_quantity` >= 1, `level_required` in 1..=99, `time_per_*` >= 1; herblore `effects` stat names collected into a vocabulary. |
  | V10 NPCs and farming | `thieving_npcs` loot items -> item universe, `coins_min` <= `coins_max`; crops: `seed_name` and `id` -> item universe, `yield_min` <= `yield_max`, `growth_time_hours` >= 1; `slayer_tasks` keys -> `enemies.json`, `min_kills` <= `max_kills`. |
  | V11 quests | `skill` -> `SkillId`; `requires_previous` -> `quests.json` (same skill, tier = previous + 1, chain acyclic); `requires_dungeon_unlock` -> `dungeons/` key; `rewards.items` -> item universe. `target` is resolved by `type`: `gather`, `craft`, `collect` -> item universe; `kill` -> `enemies.json` (or the literal `any` where the code accepts it); `slayer_task` -> `slayer_tasks.json`; `steal` -> `thieving_npcs.json`; `upgrade_building` -> `buildings.json`; other types (`prayer`, ...) are not resolved. The `type` vocabulary (`QuestRepository.kt:33-197`, `WeeklyQuestRepository.kt:176-185`) is verified only partially: unverified; unknown types are a *warn*. |
  | V12 daily, weekly, guild | daily/weekly: `skill` -> `SkillId`, `level_required` in 1..=99, `target` as V11 (weekly adds `kill_enemy`, `boss` -> `raid_bosses.json`, `slayer_task`, `mercantile`, `farming`, `guild_daily`, `agility`, with `any` allowed). Guild quests/dailies: `guild` in the skill guilds (list unverified; `GuildRepository.kt:451-498` names 14) plus `warriors`/`archers`/`mages` (`PlayerModels.kt:823-834`), `guild_level_min` <= `guild_level_max`, `rewards.items` -> item universe, `rewards.xp_skill` -> `SkillId` or empty, `target` by (guild, type) as consumed in `GuildRepository.kt:451-498`; ids unique across `guild_quests.json` and `guild_daily_quests.json` together (they share the `quest_<id>_name` text key, replaces the data half of `GuildQuestStringCoverageTest`). |
  | V13 seasonal | `pillars` subset of {bounty, expedition, boss, minigame}; `season` in {spring, summer, autumn, winter}; `bounty_tasks[].target` by `type` (`gather`, `craft`, `turn_in` -> item universe; `kill` -> `enemies.json`), `skill` -> `SkillId` or null for `kill`; `expedition_dungeon_key(s)` -> `dungeons/`; `boss_key` -> `raid_bosses.json`; `reward_tiers[].tokens` strictly increasing and <= `token_goal`, `items` -> item universe, `pet_id` -> `pets.json`; `night_market` offers have `items` xor `effect` with `effect` in {`skip_bounty_cooldowns`, `skip_minigame_cooldown`}; every dungeon/boss with `event_key` is referenced by that event's keys (*warn*). `banner_icon` and emoji fields are not validated (client art). |
  | V14 town and house | `buildings`: `tiers` not empty, `construction_level_required` non-decreasing, `materials` -> item universe; `house_tiles.items`: `rotates_to` and `name_key` -> `items` of the same file, `materials` -> item universe, `footprint_w/h` >= 1; `rooms` and `expansion` tiers' materials -> item universe. Sprite rects are presentation and only checked for non-negative size. |
  | V15 economy | `marketplace`: every item key -> item universe, `price` >= 0, `stock` parses, `mercantile_level_required` in 0..=99; `trade_routes`: `xp_ranges` and `coin_ranges` have the same threshold keys, `min` <= `max`, `level_required` of routes not duplicated; `carnival_prizes`: `type` in {equipment, pet, xp_lamp}, key -> `equipment.json` for `equipment` and -> `pets.json` for `pet`, `xp_amount` > 0 for `xp_lamp`, `requirements` -> `SkillId`; `blessings.type` known (serde), `magnitude` > 0; `mercenaries` stats >= 0, `hire_cost` > 0. |
  | V16 prestige | `skill` -> `SkillId`; per skill unique path `key`; node `effect` is a key of the closed `PrestigeEffect` enum (31 keys of `PrestigeBoosts.kt:23-53`, not the 17 listed in the `PrestigeData.kt:8-27` comment; an unknown key is a load error, see the prestige-boosts proposal); `unlock_recipe` nodes have `unlock` -> some recipe table key, and only they may have one; `races` values in the race list (list location unverified); `cost` >= 0; within a path `value` non-decreasing (*warn*, since "values are totals", `PrestigeData.kt:5-6`). |
  | V17 requirement references | every `entry` leaf names an existing entry of its table (any table; single-object tables have no entries); `skill_level` skills are skill keys; `guild_level` guilds are skill or combat guild keys; `at_least n` has at least `n` operands. Added 2026-12-05 with ADR 0002. |
  | V18 requirement cycles | no cycle over positive references across all tables: `not`, `nand`, `nor` and `at_most` flip polarity, only positive references are edges, `xor` operands are edges whatever their polarity. Each strongly connected group is reported once with one cycle path and the layer of every entry. Added 2026-12-05. |
  | V19 traits | every `traits` tag is known and its parameters are present, typed and not unknown. Added 2026-12-05. |
  | V22 tower | first tier starts at floor 1 and tiers ascend strictly; every spawn enemy is in `enemies.json` with `weight` >= 1; `start_floor` < `end_floor`; `hp_extra` and `stat_extra` finite and not negative; `encounter_rate` in (0, 1]; `recommended_level` `per_floor` and `cap` >= 1. Added 2026-12-06 (V20 gear boosts and V21 tags are in the modifiers proposal and ADR 0003). |
  | V23 equipment sets | selector has `items` xor `tags` and every item is an equipment key; at least one threshold, `pieces` >= 1 and strictly increasing, no row needs more pieces than the matched items can be worn together (distinct slots, weapons once per combat style; skipped when nothing matches), every row has modifiers that pass the V20 list rules (no `base`/`max`); *warn*: a tag no item carries, no item carries all tags, a `cumulative` row repeating a lower row's modifier, a `highest` row dropping a kind. `requires` goes through V17-V19. Added 2026-12-06. |
  | V24 armour recipes | every crafting recipe of kind `ranged_armour` or `magic_armour` has an equipment entry with the same key, `combat_style` equal to the recipe's style, a head, body, legs or boots slot, and an offence bonus above 0 for that style. Added 2026-12-07 (Android `LightArmorTest`). |
  | V25 armour materials | *warn*: an input of an armour or `material` recipe that no enemy drop (`drop_table`, `always_drops`), dungeon rare drop, gathering or thieving loot, tree log, rune or crafting recipe provides. Added 2026-12-07. |

  Issues are collected, not first-failure: `validate()` returns the whole list so one CI run shows every dangling key.
- **Determinism & time:** n/a for randomness and time (no RNG, no clock). Determinism of the loaded structure:
  tables keep file order, directory families are sorted by file name, `Table` rejects duplicate keys, so two
  loads of the same bytes are identical on every platform (important for snapshot `content_version` and for spawn
  pools built from `enemy_spawns` order).
- **Text:** none. `display_name`, `description`, `hint`, `note_texts`, `unlock_message`, `banner_text`, `lore_hint`,
  quest `name`/`description` stay in the JSON as the English source; `if-text` derives keys by convention
  (`item_<key>_name`, `dungeon_<key>_desc`, `quest_<id>_name`, ...) and the SDK returns `TextKey`s. Removing the
  English strings from the JSON is deliberately not part of this proposal (it would diverge from the Android files
  and break the CI diff against them); recorded as an open question.
- **Persistence:** none in saves. `ContentVersion` is stored in the snapshot by `if-save` (not defined here).
  Existing Android saves are unaffected; key stability is the only constraint (see Data migration).
- **Deviations:**
  1. **Stricter nulls and leniency** (Android: `coerceInputValues`, `isLenient`). Missing required keys are errors
     in both (corrects the roadmap/`content-and-text.md` wording); the SDK additionally rejects an explicit
     `null` on a non-`Option` field (Android: replaced by the default), an unknown enum value (Android: default if
     one exists, else error), unquoted strings and quoted numbers (strict JSON). *Reason:* silent coercion hides
     content typos. *Player-visible:* none if the shipped files are clean; the first CI run reports any file that
     relies on coercion (`: null` occurs 234 times in `equipment.json`, 175 in `house_tiles.json`, 41 in
     `quests.json`; whether any hits a non-nullable field is unverified), and such entries are fixed in the SDK copy.
  2. **Cross-reference validation** (Android: none at runtime, two ad-hoc tests). *Reason:* roadmap phase 0 exit
     criterion. *Player-visible:* none; a latent dangling reference is fixed in content.
  3. **Eager, all-at-once loading** (Android: lazy per table). *Reason:* one parse error is reported at start-up with
     file and position instead of inside a random screen; the cost is parsing ~1.3 MB once (milliseconds,
     `docs/sdk/content-and-text.md`). *Player-visible:* none.
  4. **Duplicate keys are errors** (Android: last wins in `associate` and in map decoding). *Reason:* a silently
     shadowed dungeon or skill is a content bug. *Player-visible:* none unless a duplicate exists (unverified).
  5. **Insertion-ordered `Table` instead of `BTreeMap`** (`docs/sdk/content-and-text.md` proposes `BTreeMap<Id, Data>`).
     *Reason:* Kotlin `Map` decoding keeps file order and Android screens iterate `.values` for display and for
     weighted pools; sorting by key would reorder shop categories, carnival prizes and equipment lists. *Cost:* one
     small `IndexMap`-style type in `if-content`.
  6. **Directory families sorted by file name** (Android: `AssetManager.list` order, unspecified). *Reason:* the
     SDK must be deterministic on every platform. *Player-visible:* possibly list order of dungeons/skills if a
     screen did not sort (unverified).
  7. **Typed `Stock` enum** instead of `JsonPrimitive` (`MarketplaceData.kt:26-30`). *Reason:* no JSON type in
     the public API and FFI. Shipped data uses only `"unlimited"` (all 93 `stock` entries, verified by search), the
     numeric and numeric-string forms stay accepted for parity with `toIntOrNull()`.
  8. **No `@Transient` runtime fields** on `SeasonalEventData` and no injected `SpellData.name`: content types hold
     file data only; the derived run (`series`, `year`, `startMs`, `endMs`) belongs to the seasonal module and the
     spell key is the table key. *Cost:* Kotlin call sites that read `spell.name` or `event.startMs` go through the
     wrapper layer (listed under Call-site changes).
  9. **`xp_table.json` not part of `Content`.** It is unused by Android (Behaviour 7). *Reason:* two sources of truth
     for the XP curve; the formula in `skills/` is the source, the file is only a parity fixture.
  10. **Derived joins split by nature**: pure id joins go into `ContentIndex`; localized sorting
      (`enemyLocations`), the potion doubling rule, `fishingLevelForCooking` and `usefulItemKeys` are rules and move
      with their domains. *Reason:* `if-content` holds no logic (`docs/sdk/crate-layout.md`).
  11. **`from_dir` behind a `fs` feature, `ContentSource` port in the core.** `docs/sdk/crate-layout.md` forbids
      `std::fs` in every crate; modding and tests still need directory loading. *Reason:* keeps `wasm32` and the
      FFI build free of file access while preserving the design's `Content::from_dir`.
- **Alternatives:**
  - Keep `serde_json::Value` plus lazy typed accessors (closest to `by lazy`): less up-front work, but loses the
    "unknown key / missing key" guarantees and the single validation pass.
  - Generate Rust types from a JSON Schema kept next to the content, so translators and modders get editor
    validation too: more tooling, but one schema also serves Kotlin until step 2 completes.
  - A real item table (`items/<key>.json` with name, kind, value) replacing the category lists and the implicit
    item universe: far better for validation and for `if-text`, but a content redesign and a bigger Android diff;
    deferred, the proposal keeps `items.json` as is.
  - Expose individual rows through FFI on demand (`handle.enemy("goblin")`) instead of whole tables: fewer bytes
    over the boundary, more calls; the current `GameDataRepository` access pattern (whole-table `by lazy`)
    favours whole tables.
- **Parity tests:**
  - Rust, phase 0 exit: every file under `sdk/content/` (all 33 top-level + 37/10/8/6/6 directory files minus
    `official_themes.json`) loads with `Content::from_dir`, and `Content::embedded()` is byte-equivalent; `validate()`
    returns no errors; a CI job diffs `sdk/content/` against `inspiration/android/app/src/main/assets/data/`.
  - Inventory fixture generated once from Kotlin (`GameDataRepository` dump: table name -> ordered key list and
    entry counts) must equal the Rust `Content` inventory, including list order of `Table`s and the sorted order of
    `trade_routes`.
  - Negative fixtures (one broken file each): unknown enemy in a dungeon spawn, missing item in a recipe material,
    boss id equal to an enemy key, duplicate dungeon `name`, missing required key, explicit `null` on a required
    field, `min` > `max`; each asserts the exact `file`, `key`, `field`, `target` and rule id of the issue.
  - Field-level spot checks against hand-read values: `goblin_cave` spawns (`giant_rat` 3, `goblin` 7,
    `encounter_rate` 0.22), `potato` crop (`growth_time_hours` 2, `seed_cost` 20), `heirloom_*` equipment with
    `heirloom_base.efficiency` 1.25, `copper_caverns` defaults (`note_threshold` 5, `note_chance_per_frame` 0.015).
  - Android tests that must pass unchanged against the SDK-backed `GameDataRepository` wrapper: `XpTableTest`
    (unaffected control), `HeirloomStatsTest` (constructs `HeirloomBase`/`EquipmentData`), `LightArmorTest`,
    `PetBattleTest`, `PetBattleReplayTest`, `CombatSimulatorTest` (raid bosses), `HiddenAchievementFeasibilityTest`
    (they read the same JSON through another path; point them at the synced content), plus
    `SeasonalCalendarTest` once its template source is switched. `BossEnemyKeyCollisionTest` becomes rule V06 and
    `GuildQuestStringCoverageTest` becomes rule V12 plus an `if-text` coverage check; both stay in Android until text
    moves.

## Open questions

- **Wording in `docs/sdk/content-and-text.md`** says Android's `coerceInputValues` "silently defaults" missing
  required keys; analysis shows missing required keys already throw, only explicit `null` is coerced. The document
  should be corrected, and it proposes `BTreeMap` where this proposal needs an insertion-ordered table.
- **`std::fs` vs `Content::from_dir`**: `docs/sdk/crate-layout.md` forbids `std::fs` in all crates; resolved here
  with a `fs` feature and a `ContentSource` port. Authors confirm, or drop `from_dir` from the core.
- **Item universe**: should the SDK introduce a real item table (see Alternatives), or is the union rule V00 acceptable
  as the long-term definition of "item exists"? V00's completeness is unverified until the first validation run.
- **Closed vocabularies** (quest and guild `type`, enemy `tags`, herblore effect
  names, building bonus names, house `category`, race list, skill-guild list): enums in `if-content` (strict) or
  strings plus validator vocabulary (looser)? This proposal uses strings plus collected vocabularies, to be tightened
  once the owning domain proposals list what code matches on. Already closed: prestige `effect` (`PrestigeEffect`)
  and equipment `slot` (`EquipSlot`).
- **IDs** (`Arc<str>` newtypes vs interned `u32`, roadmap open question 3) decides the real shape of `ItemId` etc.
- **Presentation data inside content**: `house_tiles.json` sprite rects, `emoji`, `banner_icon`, `banner_text` are
  client art. Keep them in `Content` as pass-through (this proposal), or split them into a client-owned file?
- **English text in JSON**: keep `display_name`/`description` in the SDK JSON as the English source (this proposal),
  or strip them once `if-text` owns the tables?
- **FFI record sharing**: duplicating ~100 record types in `if-ffi` mirrors every Rust type; a UniFFI-derived
  approach (`#[derive(uniffi::Record)]` behind a feature on `if-content`) would avoid a hand-written mirror. Needs
  the ADR 0003 authors' view; also `Keyed<T>` per table is verbose.
- **Content ownership during transition** (roadmap open question 6): copy + CI diff (assumed here) vs shared
  submodule.
- **Verified later**: order of `AssetManager.list`; whether any shipped file relies on `null`/lenient coercion;
  which Kotlin files read `MarketplaceItem.stock`.
- **Unverified from this analysis**: the full vocabulary of quest/guild `target` resolution per type; the meaning
  of `combat` in `xp_drops`/`boosted_skill`; whether `mining.json`/`woodcutting.json` `xp_ranges` are consumed
  (only the fishing, firemaking and runecrafting `GatheringSkillData` are loaded explicitly,
  `GameDataRepository.kt:308-318`).

## Decision log

- `2026-12-04` — open: proposal written against Android `acb5e30` (analysed without executing code; counts of
  files come from the directory listing, JSON spot checks are by reading, not by a parser run).
- `2026-12-05` — adapted, see [ADR 0002](../../architecture/decisions/0002-content-model-layers-and-text.md). Taken:
  the type inventory, strict parsing, eager loading, cross-reference validation, the `ContentSource` port with
  `from_dir` behind `fs`, the typed `Stock`, no `@Transient` fields, `xp_table.json` out of `Content`. Changed:
  tables stay sorted `KeyMap`s (no insertion-ordered `Table`; the SDK defines no display order and the
  first-pet lookup becomes an explicit `skill_pets` table); integers stay unsigned (the Kotlin wrapper converts);
  one skill type with `Option<GatheringData>`; duplicate keys inside a file are errors, overrides happen only
  between layers. Added: SDK ownership of the content (no further Android imports), layers and mods, requirement
  expressions, traits, Fluent text. Deviation 5 and the `gathering_skills` table are rejected.
- `2026-12-05` — layers implemented ([content and text](../../design/content-and-text.md)): `Table` lists every
  table and its storage shape; `Content::load(base, mods)` merges layers (whole-entry replacement, `null` removal,
  family removal by file stem, id lists merged by id without removal, single-object files replaced whole);
  `layer.json` manifests with `ignore` patterns; `Content::origin` provenance and the layer in every error and
  validation issue. `ContentSource::list(dir)` became `files()`; sources report `SourceError`.
- `2026-12-05` — requirements and traits implemented ([content and text](../../design/content-and-text.md)):
  `Requirement` (`and`, `or`, `not`, `nand`, `nor`, `xor` = exactly one, `at_least`, `at_most`; leaves
  `skill_level`, `total_level`, `combat_level`, `guild_level`, `flag`, `entry`, `badges`), `evaluate` and
  `explain`; legacy gate fields folded into `requires` at load (meanings verified in Android, cited in
  `crates/if-content/src/legacy.rs`); traits `food` and `two_handed`; rules V17-V19. The planned "progression has
  a root" rule is not separate: with no positive cycle, every group of entries already has one without positive
  references, and counting negative references would forbid the mutual exclusion Q26 allows.

- Log 2026-12-06: equipment `combat_style` became the closed `CombatStyle` enum and mercenary `combat_style` the closed `MercenaryStyle` enum; the rest of the vocabularies above are still open.
