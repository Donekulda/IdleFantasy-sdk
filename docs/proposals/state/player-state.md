# Proposal: Player state (Player, PlayerFlags, GlobalState)

- **Decision:** open
- **Fidelity:** adapted
- **Reference:** IdleFantasy-android @ `acb5e303`

## Origin

- **Source:** `app/src/main/kotlin/com/fantasyidler/data/model/Player.kt:14-45` (Room row),
  `data/model/PlayerModels.kt:10-394` (`PlayerFlags`), `:781-821` (`Skills`), `data/model/ElderSkills.kt:11-27`,
  `data/model/GlobalState.kt:8-22`, `repository/PlayerRepository.kt` (all writers),
  `ui/viewmodel/HomeViewModel.kt:2159-2174` (`combatLevelFrom`, `totalLevelFrom`). All Kotlin paths below are relative
  to `app/src/main/kotlin/com/fantasyidler/`.
- **Kind:** data model and repository logic.
- **Purpose:** holds everything a character is: skill XP and levels, coins, and nearly all other progress.
- **Behaviour:**
  1. **One row, JSON columns.** `players` has `id = 1`, `skill_levels` (`Map<String, Int>`), `skill_xp`
     (`Map<String, Long>`), `inventory`, `equipped`, `flags`, `pets` (JSON strings) and `coins` (`Long`)
     (`Player.kt:14-45`).
  2. **Skills.** 23 mainland keys (`PlayerModels.kt:813-817`). Every new character has level 1 and XP 0 in all of them,
     hitpoints included (`:819-820`). Levels are stored, and recomputed with `XpTable.levelForXp` on every XP write
     (`PlayerRepository.kt:281-284,386,428,451,466,493-496,1230-1239`).
  3. **XP has no cap.** XP is added with plain `Long` addition (overflow unchecked); levels stop at 99. `deductSkillXp`
     floors at 0 (`:445-456`). Only heirloom item XP (`:208`) and pet XP (`:1593`) are capped, at the level-99 threshold
     (13,034,431).
  4. **Skill capes.** On the first crossing from below 99 to 99, `<skill>_cape` (`hp_cape` for hitpoints, `:41-44`) is
     added to the inventory if absent. This happens in `applySessionResults` (`:286-293`), `buryBonesAtomic`
     (`:498-505`) and `applyMultiSkillResults` (`:1240-1246`). `awardMissingCapes` (`:586-603`) repairs levels of 99
     reached on other paths. Elder skills award no capes.
  5. **Elder Isle pool.** `elder_skill_levels` / `elder_skill_xp` live in `PlayerFlags` (`PlayerModels.kt:330-334`);
     absent key = level 1, 0 XP. The roster has **12** skills (`ElderSkills.kt:17-26`); the comments saying 13
     (`:25`) and 16 (`PlayerModels.kt:330-331`) do not match the code.
  6. **Total level** = sum of the stored levels of the keys that are in `Skills.ALL` (a missing key counts 0).
     **Combat level** = `(0.65 * max((atk + str) / 2.0, ranged, magic) + (def + hp) * 0.25).toInt()`, at least 1;
     missing skills count 1 (`HomeViewModel.kt:2159-2174`).
  7. **Coins.** `Long`. `addCoinsUnlocked` and `spendCoinsUnlocked` reject negative amounts; spending is refused when
     `coins < amount` (`PlayerRepository.kt:578-629`). There is no game cap: the `coerceAtMost(Long.MAX_VALUE)` at
     `:568,581` has no effect, and `player.coins + x` elsewhere (`:395,1141,1176,1262,1606`) can overflow.
  8. **Atomicity** is a `Mutex` around read-decode-modify-encode-upsert (`:112`); `*Unlocked` variants exist for callers
     already holding it. `applyCraftingResult` (`:1775`) and `consumeMaterials` (`:1869`) take no lock and have no
     caller in `app/src/main` (dead code).
  9. **`PlayerFlags`** is one serialized object with well over 100 fields that mixes game rules, session state and UI
     preferences (classification under *Persistence*).
  10. **`global_state`** is a key/value table: `hole_depth`, `last_dig_time`, `onboarding_complete`,
      `active_save_slot` (`GlobalState.kt:15-22`).
  11. **New character / reset** (`createDefaultPlayer`, `PlayerRepository.kt:2225-2276`): 0 coins, default skills,
      starter items (see [inventory and equipment](inventory-and-equipment.md)), and a list of preferences carried over
      from the previous character (`:2248-2268`), among them the gameplay settings `foodEatThresholdPct`,
      `foodEatOrder` and `dailyResetHour`.
- **Inputs / data:** `PlayerFlags` serial names; no JSON assets beyond what the operations read (`equipment`,
  `blessings`, `spells`, `prestigeTrees`, `townBuildings`).
- **State & side effects:** Room writes; some operations also schedule notifications (`BuffNotificationScheduler`,
  `:1323-1324,1467`).
- **Callers:** `PlayerRepository` and `PlayerDao` are referenced by 68 files: the repositories (`SessionRepository`,
  `QueuedSessionStarter`, `WorkerQueuedSessionStarter`, `Slayer/Church/Town/House/Farming/Monument/Carnival/
  SeasonalEvent/PetArena/Guild/Story/Title/SaveSlotRepository`, `BackupScheduler`), about 35 ViewModels, a few screens,
  `MainActivity`, `receiver/BootReceiver` and `receiver/BackupAlarmReceiver`. Screens observe `playerFlow`
  (`PlayerRepository.kt:118`) and decode the JSON columns themselves.
- **Platform coupling:** Room, `Mutex`/coroutines, `System.currentTimeMillis()`, `Calendar` (`:662-666`),
  `BuildConfig.VERSION_CODE` (`:2243`).

## Proposal

- **Target:** `if-core`, new module `state/` (`state/mod.rs` with `GameState`, `state/skills.rs`, `state/error.rs`),
  per `docs/sdk/crate-layout.md` (`data/model/*`, `PlayerFlags` -> `state/`). Inventory, equipment and their
  operations are covered by [inventory and equipment](inventory-and-equipment.md).
- **Replaces:**
  - **Adoption step:** step 4 (whole engine, `docs/sdk/bindings.md`) for the state itself. At step 3 the same types
    are built from a Room snapshot for each `Collect`. `combatLevelFrom` / `totalLevelFrom` can move at step 1. Needed
    in the SDK first: `skills::xp` (exists), `state/`, `if-save` with `import_android_export`, and the units that own
    the remaining flag groups.
  - **Removed from Android:** `data/model/Player.kt`; `PlayerFlags` and its value classes in `PlayerModels.kt:10-657`
    as the later units arrive; `Skills` constants become generated or thin constants; in `PlayerRepository.kt` the
    getters (`:145-167`), XP writers (`:253-313,367-471`), coin operations (`:578-629`), `migrateHpKey` (`:129-143`),
    `awardMissingCapes` (`:586-603`), `createDefaultPlayer` (`:2225-2276`) and the dead `applyCraftingResult` /
    `consumeMaterials`; `HomeViewModel.kt:2159-2174`; at step 4 `PlayerDao` and the `players` table.
  - **Stays in Android:** Compose UI and ViewModel UI state; themes; notifications and alarms (driven by events and
    `next_wakeup()`); backup scheduling and its settings; save slots as files holding snapshot bytes;
    `global_state.active_save_slot` and `onboarding_complete`; client preferences (below), stored per save slot next to
    the snapshot.
  - **Kotlin-facing surface:**

```kotlin
data class SkillView(val skill: String, val level: Int, val xp: Long, val xpToNext: Long, val progress: Float)
data class PlayerView(
    val coins: Long,                    // saturated at Long.MAX_VALUE
    val totalLevel: Int,
    val combatLevel: Int,
    val skills: List<SkillView>,        // all mainland skills, absent ones included
    val elderSkills: List<SkillView>,
)
data class LegacyUiPrefs(/* the client-preference fields of an imported save */)

class Engine {
    fun playerView(): PlayerView
    fun execute(command: Command): List<Event>      // @Throws(CommandException::class)
    fun snapshot(): ByteArray
}
sealed class Event {
    data class XpGained(val pool: SkillPool, val skill: String, val amount: Long) : Event()
    data class LevelUp(val pool: SkillPool, val skill: String, val level: Int) : Event()
    data class CapeAwarded(val item: String) : Event()
    data class CoinsChanged(val balance: Long) : Event()
}
```

  There is no public "add XP" or "add coins" command: both happen inside rule operations (collect, claim, buy, sell).
  Debug grants (`debugAddSkillXp`, `PlayerRepository.kt:459`) need a debug-only command.
  - **Call-site changes:** ViewModels stop decoding `player.skillXp` / `skillLevels` / `coins` and read `playerView()`
    after each command or advance (`playerFlow` becomes a `StateFlow` the app refreshes). `getSkillLevels`,
    `getSkillXp` and `getFlags` disappear with their callers. `addCoins` / `spendCoins` call sites (for example
    `TownRepository.kt:224`, `HouseRepository.kt:678-690`) move into the SDK operation that grants or charges.
    `updateFlags` / `updateFlagsAtomically` have no SDK equivalent: each caller becomes a specific command or a client
    preference write.
  - **Behaviour change for players:** see *Deviations*. In short: coins and XP can no longer wrap negative; a cape is
    awarded on every path that reaches 99, immediately; total level of an old save may rise by 1 per skill it never
    stored.
  - **Data migration:** needs `import_android_export` (details under *Persistence*).
- **Shape:**

```rust
// if-core/src/state/mod.rs
#[derive(Serialize, Deserialize)]
pub struct GameState {
    version: SaveVersion,
    skills: Skills,
    inventory: Inventory,                 // see inventory-and-equipment
    equipment: Equipment,                 // see inventory-and-equipment
    coins: u64,                           // see Open questions (Wallet, currencies proposal D29)
    flags: BTreeSet<Key>,                 // one-off booleans, read by Requirement::Flag
    clock: ClockConfig,
    game_time: GameTime,
    stamps: SaveStamps,                   // time::SaveStamps
    rng: RngState,                        // rng::RngState
}

impl GameState {
    pub fn new(input: NewGame) -> Self;   // master seed and `now` are inputs
    pub fn skills(&self) -> &Skills;
    pub fn inventory(&self) -> &Inventory;
    pub fn equipment(&self) -> &Equipment;
    pub fn coins(&self) -> u64;
    pub fn total_level(&self) -> u32;
    pub fn combat_level(&self) -> u32;

    pub(crate) fn grant_xp(&mut self, content: &Content, grant: XpGrant) -> Result<XpOutcome, StateError>;
    pub(crate) fn deduct_xp(&mut self, pool: SkillPool, skill: &SkillId, amount: u64) -> Result<(), StateError>;
    pub(crate) fn reset_skill(&mut self, skill: &SkillId) -> Result<(), StateError>;   // prestige
    pub(crate) fn earn_coins(&mut self, amount: u64);                                  // saturating
    pub(crate) fn spend_coins(&mut self, amount: u64) -> Result<(), StateError>;
}
impl RequirementState for GameState {}    // mainland levels; guild_level, has_entry, badges: 0/false until their units

// state/skills.rs
pub enum SkillPool { Mainland, ElderIsle }
pub struct Skills { mainland: BTreeMap<SkillId, u64>, elder: BTreeMap<SkillId, u64> }   // XP only
impl Skills {
    pub fn xp(&self, pool: SkillPool, skill: &SkillId) -> u64;     // absent = 0
    pub fn level(&self, pool: SkillPool, skill: &SkillId) -> Level; // derived by skills::xp
}
pub struct XpGrant { pub pool: SkillPool, pub skill: SkillId, pub amount: u64 }   // already multiplied
pub struct XpOutcome { pub before: Level, pub after: Level, pub cape: Option<ItemId> }

// state/error.rs
pub enum StateError {
    UnknownSkill { skill: SkillId },
    UnknownItem { item: ItemId },
    NotEnough { what: Resource, need: u64, have: u64 },    // same shape as currencies D34
    // equipment variants: see inventory-and-equipment
}
pub enum Resource { Coins, Item(ItemId) }
```

- **Engine integration:** no command of its own. `grant_xp` emits `XpGained`, `LevelUp`, `CapeAwarded`; it is the only
  XP entry point, so capes and level-ups cannot be skipped. Multipliers (boosts, sigils, pets) are applied by
  `modifiers` before the call; quest hooks and heirloom mirroring subscribe in the settlement layer, not in `state/`.
- **Content:** the skill list (`if-content` registry), the elder roster (12 keys, constant in `if-core`) and
  `equipment` for the cape check. No schema change.
- **Determinism & time:** no clock or RNG inside `state/`; `RngState` and `SaveStamps` are stored values. `now` and the
  seed enter through `NewGame` and the `Clock` port.
- **Text:** none; skills and items are returned as keys.
- **Persistence:** the snapshot is the serde form of `GameState` inside the `if-save` envelope (integrity per ADR
  0010). Levels are not saved. Android import: `skill_xp` is taken, `skill_levels` is ignored, legacy key `hp` is added
  to `hitpoints`, keys outside the skill list (stale `combat`) are dropped and reported, negative coins or XP become 0.
  Decomposition of `PlayerFlags` (line numbers in `PlayerModels.kt`):

  | Android fields | SDK home | Owner |
  |---|---|---|
  | `elder_skill_levels/xp` (330-334) | `Skills::elder` (levels dropped) | this unit |
  | `sea_serpent_defeated`, `elder_isle_unlocked`, `magic_bean_planted` (236, 323-325) | `flags` | this unit |
  | `seen_item_keys`, `locked_items` (250, 300) | `inventory` | inventory proposal |
  | `active_weapon_slot`, `armor_loadouts`, `ranged_loadout_arrow_key`, `magic_loadout_spell_name` (17-30) | `equipment` | inventory proposal |
  | `current_hp`, `equipped_food/arrows/runes`, `active_spell`, `food_eat_*`, `active_potion_key` (12-16, 32-33, 228) | `CombatPrefs` | combat |
  | `ironman`, `on_elder_isle`, `ironman_race_locked` (224, 315, 329) | active set (spheres); race lock with `Character` | spheres-and-effects |
  | `xp_boost_*`, `prestige_xp_boosts`, `active_blessing_*` (41-43, 146-148, 220) | active set (effects) | spheres-and-effects, economy |
  | `character_*`, `race_last_changed_at`, `island_name*` (44-60, 204, 214, 367-369) | `Character` | character unit |
  | `session_queue`, `*_repeat_*`, `recent_sessions`, `heirloom_mirror_targets` (38, 62-74, 166) | `SessionBook` | sessions |
  | `heirloom_xp` (35) | `Inventory` or modifiers state | heirloom unit |
  | `hired_*`, `carnival_*_cooldown_at`, `carnival_difficulties` (113-118, 238-245) | `economy` | economy |
  | `daily_*`, `weekly_*`, `*_pity_*`, `guild_*`, `story_*`, `elder_quests_completed` (82-111, 124-140, 150, 344-365) | `quests`, `guilds` | quests, guilds |
  | `skill_prestige`, `prestige_*` (206-216) | `prestige` | prestige |
  | `town_building_tiers`, `monument_*`, `house*`, `farming_fertilizer`, `last_crop_by_patch`, `last_fertilizer_key` | `town`, `housing`, `farming` | those units |
  | `slayer_*`, `active_slayer_task`, `foretelled_tasks`, `pending_slayer_*` | `slayer` | slayer |
  | `pet_*` and the `pets` column | `pets` | pets |
  | `seasonal_*`, `tower_*`, `boss_coin_*`, `dungeon_runs`, `enemy_kills`, `unlocked_dungeons`, `skilling_dungeon_notes`, `dungeon_last_run_stats` | `seasonal`, combat and world progress | those units |
  | `elder_craft_queue`, `embedded_sigils` (337-340) | Elder Isle, sockets | sockets-and-sigils |
  | `lifetime_stats`, `hidden_*`, `unlocked_titles`, `equipped_title`, `character_created_at` | `stats`, titles, `Character` | achievements |
  | `daily_reset_hour` (111) | `ResetClock` | game-clock |
  | `battery_prompt_shown`, `backup_*`, `last_backup_*`, `last_seen_version_code`, `theme_preference`, `font_scale`, `show_*`, `collapsible_town_grid`, `town_grid_expanded`, `profile_layout`, `compact_numbers`, `swipe_between_tabs`, `hide_completed_quests`, `carnival_tab`, `story_popups`, `story_tab_visible`, `shop_keep_one_of_each`, `seasonal_banner_reshown_event_id`, `seasonal_minigame_easy_mode`, `player_notes`, `bulk_sell_receipts` | client (`LegacyUiPrefs`) | stays in Android |

  `guild_reputation` and `guild_daily_migration_done` are consumed by the importer and not stored. A field whose owning
  unit is not implemented yet must be kept verbatim by the importer (or the import refused), never silently dropped.

- **Deviations:**
  1. **Levels are derived, not stored.** One source of truth. No visible change.
  2. **Saturating arithmetic** for XP and coins; unsigned types. Android can wrap; no reachable play value differs.
  3. **Every XP path goes through one operation that awards capes.** Android repairs misses later with
     `awardMissingCapes`. Visible: a cape appears at once.
  4. **Total level counts every skill, absent ones as level 1.** Android counts a missing key as 0, which only affects
     saves created before a skill existed. Visible: their total level rises.
  5. **Typed sub-states instead of one flags blob; UI preferences leave the save.** Cost: the app must persist
     preferences itself and rewire every `updateFlags` caller.
  6. **Mutation only through operations** (`pub(crate)`), instead of "write the whole flags object".
- **Alternatives:**
  - Keep `PlayerFlags` as one serde struct in the SDK: cheapest import, but keeps lost-update hazards and UI fields in
    game state.
  - Store levels beside XP as Android does: avoids a lookup (a binary search over 99 entries), but can disagree.
  - `Skills` as `[u64; N]` indexed by a closed skill enum: faster, but blocks content-defined skills.
- **Parity tests:**
  - New state: all 23 skills level 1 / XP 0, 0 coins, total level 23, combat level 1 (formula gives
    `0.65 * 1 + 2 * 0.25 = 1.15`).
  - Combat level: all of atk, str, def, hp = 99 and ranged = magic = 1 gives `(0.65 * 99 + 198 * 0.25).toInt() = 113`.
  - XP 13,034,430 + 1 on mining: level 98 -> 99, `mining_cape` awarded once; again after `deduct_xp` and re-grant with
    the cape still owned: not awarded. Hitpoints awards `hp_cape`. Elder pool awards none.
  - `spend_coins(coins + 1)` returns `NotEnough` and changes nothing; `earn_coins(u64::MAX)` saturates.
  - Android tests: `repository/SaveRoundTripTest.kt` (round trip, becomes the importer test),
    `simulator/XpTableTest.kt`, `repository/QueueLevelStampTest.kt`, `repository/ElderXpPredictionTest.kt`. Whether
    they run unchanged against an SDK-backed `PlayerRepository` is unverified.

## Open questions

- **Coins vs wallet:** the planned shape is `coins: u64`, but `proposals/core/currencies.md` (D29, accepted by the
  authors 2026-12-07 in its text, index decision `open`) replaces it with `wallet: Wallet`. Build the wallet now, or
  keep `coins` behind `coins()` / `earn_coins` / `spend_coins` so the swap stays local?
- `docs/domains/` has no `state` folder, which the workflow expects for a proposal domain: add it, or move these two
  proposals to `core/`?
- Elder roster: constant in `if-core` or content? And which count is intended (code: 12)?
- Should `player_notes` and `bulk_sell_receipts` travel inside the save instead of the client preferences?
- Where does `hole_depth` / `last_dig_time` go (`global_state`, per save)? Their users were not traced: unverified.
- Documents outside `proposals/` to change: `docs/design/state-model.md` (still a stub).

## Decision log

- `2026-12-10` — open: proposal written against Android `acb5e303` (analysed by reading; no tests were run).
- `2026-12-10` — Phase 3 follows the plan where it is narrower than this proposal: `GameState` holds skills, inventory,
  equipment, coins (`u64`, until the currencies wallet), save stamps and the RNG state. Loadouts, item locks, seen items,
  the Elder Isle pool, flags and capes are not built. An inventory has an optional capacity (unset by default, as Android).
