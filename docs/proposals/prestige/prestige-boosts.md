# Proposal: PrestigeBoosts (prestige tree math)

- **Decision:** adapted (2026-12-06, see Decision log)
- **Fidelity:** faithful
- **Reference:** IdleFantasy-android @ `acb5e30`

## Origin

- **Source:** `app/src/main/kotlin/com/fantasyidler/simulator/PrestigeBoosts.kt:20-179`; data model
  `app/src/main/kotlin/com/fantasyidler/data/json/PrestigeData.kt:5-54`; content
  `app/src/main/assets/data/prestige_paths.json` (22 skill trees, `skill` keyed list). No dedicated Android test
  exists (searched `app/src/test`: none references `PrestigeBoosts`), so parity fixtures have to be generated from
  Kotlin.
- **Kind:** function (pure `object`); input is the content trees plus the `PlayerFlags` god object.
- **Purpose:** turns the player's prestige state (how often each skill was prestiged, which tree nodes were bought,
  race, ironman) into numbers: the total of an effect for a skill ("+20% XP in mining"), spent and unspent points,
  the lifetime point cap, whether prestiging a skill still earns anything, and the flow-state yield multiplier.
- **Behaviour:**
  1. **Data shape** (`PrestigeData.kt:29-54`): a `PrestigeSkillTreeData(skill, paths[])`; a path has `key`, `auto`
     (default false) and ordered `nodes[]`; a node has `id`, `cost`, `effect` (string), `value` (double, default
     0.0; "the TOTAL granted at that node, not an increment", `PrestigeData.kt:5-6`), optional `races[]` (lowercase
     race keys) and optional `unlock` (recipe key). 22 skills have a tree.
  2. **Effect keys** are 31 `const val` strings (`PrestigeBoosts.kt:23-53`): `xp_pct`, `yield_pct`, `flow_rate`,
     `flow_interval_reduction`, `combat_stat_flat`, `session_floor_min`, `cape_scaling`, `bonus_roll_pct`, `coin_pct`,
     `crop_rotation_pct`, `crop_rotation_always`, `tool_eff_pct`, `success_chance_pct`, `reclaim_pct`, `heal_pct`,
     `death_keep_pct`, `queue_slot`, `pet_boost_pct`, `blessing_duration_pct`, `blessing_cost_pct`,
     `potion_bonus_flat`, `input_save_pct`, `builder_discount_pct`, `slayer_points_pct`, `sell_price_pct`,
     `double_hit_pct`, `second_chance`, `foretell_slots`, `slayer_multi_task`, `unlock_recipe`, `per_level_bonus`.
     The KDoc in `PrestigeData.kt:8-27` documents only 17 of them; the other 14 are used by 79 nodes in the JSON
     (counted by search, `prestige_paths.json`). Whether any node uses a key outside these 31 is unverified.
  3. `playerRace(flags)` = `flags.characterRace.lowercase().ifBlank { "human" }` (`:59-60`; blank = unset = human; no
     trimming of non-blank values). `isNodeAvailableToRace(node, race)` = `node.races == null || race in node.races` (`:62-63`).
  4. `activeNodes(trees, flags, skill)` (`:70-83`): empty list when the skill has no tree. For each path in file order:
     an **auto** path yields `nodes.take(min(prestige, size))` where `prestige = flags.skillPrestige[skill] ?: 0`; a
     purchased path yields the nodes whose `id` is in `flags.prestigeNodes[skill]`, in tree order. Prerequisite
     chains are *not* checked here (only at purchase, `PlayerRepository.kt:1499-1504`). Race locks gate purchasing
     only, so purchased race nodes stay active after a race change (`:15-17`). Result items are `(pathKey, node)`.
  5. `effectTotal(...)` (`:86-95`) = filter active nodes by `node.effect == effect`, group by **path key**, take the
     **max** `value` per group, **sum** the maxima (`Double`, paths in file order); 0.0 if nothing applies.
  6. `spentPoints` (`:102-107`) = sum of `cost` of owned nodes in non-auto paths only (owned auto ids are ignored,
     which refunds legacy purchases of XP tiers). `unspentPoints` = `(prestigePointsEarned[skill] ?: 0) - spent`,
     floored at 0 (`:109-110`).
  7. `raceProficiencies(trees)` (`:113-127`): race key -> skills (de-duplicated) that have at least one node locked
     to that race, `LinkedHashMap` in tree-map order.
  8. `pointCapForRace(tree, race, raceLocked)` (`:134-137`): sum of `cost` of every node of every non-auto path; when
     `raceLocked` (ironman) only nodes available to `race` count; `null` tree -> 0.
  9. `autoTierCount(tree)` (`:140-141`): largest node count among auto paths, 0 if none or no tree.
  10. `prestigeHasReward(trees, flags, skill)` (`:148-153`): no tree -> `true` (legacy unlimited prestiging); else true
      when `cap > 0 && earned < cap` (cap = `pointCapForRace(tree, playerRace(flags), flags.ironman)`), or when
      `prestige < autoTierCount(tree)`.
  11. `capeScalingBySkill` (`:156-162`): for each tree, `effectTotal(CAPE_SCALING).toInt()`; kept only if `> 1`.
  12. `flowMultiplier(trees, flags, skill, elapsedMs)` (`:165-178`): `rate = effectTotal(FLOW_RATE)`; if `rate <= 0.0`
      or `elapsedMs <= 0` return 1.0. `interval = max(60.0 - effectTotal(FLOW_INTERVAL_REDUCTION), 10.0)` minutes;
      `intervals = (elapsedMs / 60_000.0 / interval).toInt()` (truncation); `pct = min(intervals * rate, 100.0)`;
      result `1.0 + pct / 100.0`. Constants `FLOW_BASE_INTERVAL_MIN = 60.0`, `FLOW_CAP_PCT = 100.0` (`:55-56`); the
      10-minute floor is a literal at `:174`.
  13. Engine rules documented in the KDoc (`:8-19`): node values are authored as totals per tier; independent paths
      stack additively; prestige effects apply to ironmen too (earned, not bought).
- **Inputs / data:** `GameDataRepository.prestigeTrees: Map<String, PrestigeSkillTreeData>` (`prestige_paths.json`,
  re-keyed by `skill`, `GameDataRepository.kt:257-259`); from `PlayerFlags`: `characterRace`
  (`PlayerModels.kt:46`), `skillPrestige` (`:206`), `prestigePointsEarned` (`:208`), `prestigeNodes` (`:210`),
  `ironman` (`:315`). `elapsedMs` comes from `BoostRepository.flowElapsedMs` (session wall clock times the streak of
  earlier sessions of the same skill, `BoostRepository.kt:137-140`).
- **State & side effects:** none. Pure; takes `PlayerFlags` read-only. (`PlayerRepository.prestigeSkill` and
  `purchasePrestigeNode` mutate state, outside this unit.)
- **Callers:** `BoostRepository.kt:25` (`effectTotal`, the funnel for 30 more accessors at `:41-232`: XP, yield, flow,
  combat stats, coin, crop rotation, tool efficiency, thieving, reclaim, heal, death keep, queue slots, pet, blessing,
  potion, input save, builder, slayer, sell price), `BoostRepository.kt:56,74,79,106,229-232`;
  `PlayerRepository.kt:932,967,1383,1384,1499-1504,2323`; `PrestigeViewModel.kt:90-159`; `BonusesTab.kt` (12 uses,
  profile bonuses screen); `AchievementsViewModel` (2), `CombatViewModel` (2), `HomeViewModel` (1),
  `InventoryViewModel` (1), `NavBadgeViewModel` (1), `SkillsViewModel` (2), `GameStrings` (1); `raceProficiencies` ->
  `CharacterSetupSheet.kt:164`, `CharacterCustomizationSheet.kt:358`.
- **Platform coupling:** none, apart from taking the Kotlin `PlayerFlags`.

## Proposal

- **Target:** `if-core`, module `skills::prestige` (same file as `PrestigePoints`; split into
  `skills/prestige/{points,boosts}.rs` if it grows). Reads `if-content` types `PrestigeSkillTreeData`,
  `PrestigePathData`, `PrestigeNodeData` (`sdk/crates/if-content/src/schema/world.rs:173-209`). The unit's output
  feeds `modifiers` (see `core/modifiers.md`): `effect_total` is the source of the `Prestige` modifiers.
- **Replaces:**
  - **Adoption step:** step 1 for the pure math (the trees come from the SDK's byte-identical content copy or, until
    step 2, are passed in by the wrapper); step 3 for the 31 `BoostRepository` accessors that consume it
    ("collect/settlement and modifiers"). Needs first: `skills::xp`, the typed `PrestigeEffect` in `if-content`,
    `if-ffi` records below.
  - **Removed from Android:** `PrestigeBoosts.kt:20-179` shrinks to a wrapper (one object, delegating getters; the 31
    `const val` keys become a Kotlin `enum` re-export so `BoostRepository.kt:41-232` compiles). The data classes
    `PrestigeData.kt:29-54` are replaced by generated records (typealias file, as in the content-types proposal).
    `prestige_paths.json` moves to `sdk/content/`. At step 3, `BoostRepository.kt:24-232` (about 210 lines) shrinks to
    lookups over one SDK result record.
  - **Stays in Android:** reading `PlayerFlags` and building the `PrestigeProgress` record (until step 4);
    `PrestigeViewModel` UI state, node tooltips and localisation (`GameStrings`); purchase flow and Room writes in
    `PlayerRepository.purchasePrestigeNode` (`:1499-1504`, until the purchase command exists in the SDK);
    `BoostRepository.xpBoostFactor` (the 2x boost timestamps, not prestige tree math); `flowElapsedMs`
    (reads `flags.recentSessions`; belongs with sessions).
  - **Kotlin-facing surface:** one input record (the three flag maps plus race and ironman, so the wrapper copies
    fields without logic) and coarse result records. Effect totals are returned per skill in one call so the
    Android code does 30 map lookups instead of 30 FFI calls.

```kotlin
// Generated by UniFFI (package uniffi.if_ffi)
enum class PrestigeEffect {
    XP_PCT, YIELD_PCT, FLOW_RATE, FLOW_INTERVAL_REDUCTION, COMBAT_STAT_FLAT, SESSION_FLOOR_MIN, CAPE_SCALING,
    BONUS_ROLL_PCT, COIN_PCT, CROP_ROTATION_PCT, CROP_ROTATION_ALWAYS, TOOL_EFF_PCT, SUCCESS_CHANCE_PCT,
    RECLAIM_PCT, HEAL_PCT, DEATH_KEEP_PCT, QUEUE_SLOT, PET_BOOST_PCT, BLESSING_DURATION_PCT, BLESSING_COST_PCT,
    POTION_BONUS_FLAT, INPUT_SAVE_PCT, BUILDER_DISCOUNT_PCT, SLAYER_POINTS_PCT, SELL_PRICE_PCT, DOUBLE_HIT_PCT,
    SECOND_CHANCE, FORETELL_SLOTS, SLAYER_MULTI_TASK, UNLOCK_RECIPE, PER_LEVEL_BONUS
}

data class PrestigeProgress(                      // mirrors PlayerFlags.characterRace/ironman/skillPrestige/...
    val race: String,                             // raw characterRace; the SDK normalises (lowercase, blank = human)
    val ironman: Boolean,
    val skillPrestige: Map<String, Int>,
    val pointsEarned: Map<String, Int>,
    val ownedNodes: Map<String, List<String>>,
)
data class SkillEffectTotals(val skill: String, val totals: Map<PrestigeEffect, Double>)  // only effects of active nodes
data class ActivePrestigeNode(val pathKey: String, val node: PrestigeNodeData)
data class PrestigeSkillSummary(
    val skill: String, val spentPoints: Int, val unspentPoints: Int, val pointCap: Int,
    val autoTierCount: Int, val hasReward: Boolean,
)

// on ContentHandle (content-types proposal)
fun prestigeEffectTotals(progress: PrestigeProgress): List<SkillEffectTotals>        // every skill with a tree
fun prestigeActiveNodes(progress: PrestigeProgress, skill: String): List<ActivePrestigeNode>
fun prestigeSkillSummary(progress: PrestigeProgress, skill: String): PrestigeSkillSummary
fun prestigeSummaries(progress: PrestigeProgress): List<PrestigeSkillSummary>        // BoostRepository.unspentPointsBySkill
fun prestigeRaceProficiencies(): Map<String, List<String>>                           // content only; sorted by key
// Counts cross as Kotlin Int/Long; the Rust u32/u64 saturate on conversion (decision 3).
fun prestigeFlowMultiplier(progress: PrestigeProgress, skill: String, elapsedMs: Long): Double
fun prestigeCapeScalingBySkill(progress: PrestigeProgress): Map<String, Int>
fun prestigePointCap(skill: String, race: String, raceLocked: Boolean): Int
fun prestigeNodeAvailableToRace(node: PrestigeNodeData, race: String): Boolean
fun prestigePlayerRace(characterRace: String): String
```

  - **Call-site changes:** `PrestigeBoosts.effectTotal(trees, flags, skill, effect)` becomes a lookup in a memoised
    `prestigeEffectTotals(PrestigeProgress.from(flags))` (`BoostRepository.kt:25`, which feeds the accessors at
    `:41-232`); `PrestigeBoosts.flowMultiplier` (`BoostRepository.kt:56`), `capeScalingBySkill` (`:74`),
    `unspentPoints` (`:79`), `activeNodes` (`:106,229`) each map to the matching call above. `PlayerRepository.kt:932,967`
    use `prestigePlayerRace`; `:1383-1384` use `prestigeSkillSummary` (`hasReward`, `pointCap`); `:1499-1504` use
    `prestigeNodeAvailableToRace` and `prestigeSkillSummary.unspentPoints`; `:2323` uses `prestigeCapeScalingBySkill`.
    `PrestigeViewModel.kt:90-159` replaces five calls with one `prestigeSkillSummary`. `GameDataRepository.prestigeTrees`
    stays for node rendering. The memoisation key is the `PrestigeProgress` value (data class equality), so a flag
    change that does not touch prestige does not recompute.
  - **Behaviour change for players:** none for numbers. One visible difference: `raceProficiencies` lists skills per
    race in alphabetical key order instead of file order (see Deviations, 4). A node whose `effect` is not one of the
    31 keys is now rejected at content load instead of being silently inert (no shipped node is known to do this:
    unverified until the validator runs).
  - **Data migration:** none for saves: `skill_prestige`, `prestige_points_earned`, `prestige_nodes`, `character_race`,
    `ironman` keep their JSON shape and are imported as they are (`docs/design/persistence.md`). Content change:
    `PrestigeNodeData.effect` becomes an enum in `if-content`; the JSON stays byte-identical.
- **Shape:**

```rust
// if-content: effect becomes a closed 31-key enum (serde snake_case); STRICT parsing: an unknown key is a
// validation error at load (decided 2026-12-06). The code list PrestigeBoosts.kt:23-53 is authoritative.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrestigeEffect { XpPct, YieldPct, FlowRate, FlowIntervalReduction, CombatStatFlat, SessionFloorMin,
    CapeScaling, BonusRollPct, CoinPct, CropRotationPct, CropRotationAlways, ToolEffPct, SuccessChancePct,
    ReclaimPct, HealPct, DeathKeepPct, QueueSlot, PetBoostPct, BlessingDurationPct, BlessingCostPct,
    PotionBonusFlat, InputSavePct, BuilderDiscountPct, SlayerPointsPct, SellPricePct, DoubleHitPct,
    SecondChance, ForetellSlots, SlayerMultiTask, UnlockRecipe, PerLevelBonus }
// PrestigeNodeData.effect: PrestigeEffect   (was String)

// if-core/src/skills/prestige/boosts.rs
pub const FLOW_BASE_INTERVAL_MIN: f64 = 60.0;
pub const FLOW_MIN_INTERVAL_MIN: f64 = 10.0;     // literal at PrestigeBoosts.kt:174
pub const FLOW_CAP_PCT: f64 = 100.0;

/// Race stays a lowercase string key (no `Race` newtype, no `races.json`): lowercase, blank = "human"
/// (PrestigeBoosts.playerRace; no trimming of non-blank values, as Android).
pub const DEFAULT_RACE: &str = "human";
pub fn player_race(raw: &str) -> String;

/// A small BORROWED input for the pure functions; replaces the PlayerFlags argument. It is a separate type from the
/// future engine `PrestigeState` (state-model), which hands out a `PrestigeProgress` view of its own fields; the
/// functions never take the state itself. The FFI wrapper builds an owned twin record from the Kotlin flags.
#[derive(Copy, Clone, Debug)]
pub struct PrestigeProgress<'a> {
    pub race: &'a str,                                    // raw character_race
    pub ironman: bool,
    pub skill_prestige: &'a BTreeMap<SkillId, u32>,
    pub points_earned: &'a BTreeMap<SkillId, u32>,
    pub owned_nodes: &'a BTreeMap<SkillId, BTreeSet<NodeId>>,
}

pub struct ActiveNode<'c> { pub path_key: &'c str, pub node: &'c PrestigeNodeData }

pub struct PrestigeBoosts<'c> { /* &'c Table<PrestigeSkillTreeData> */ }
impl<'c> PrestigeBoosts<'c> {
    pub fn new(trees: &'c Table<PrestigeSkillTreeData>) -> Self;
    pub fn active_nodes(&self, p: &PrestigeProgress<'_>, skill: &SkillId) -> Vec<ActiveNode<'c>>;
    pub fn effect_total(&self, p: &PrestigeProgress<'_>, skill: &SkillId, effect: PrestigeEffect) -> f64;
    pub fn effect_totals(&self, p: &PrestigeProgress<'_>) -> BTreeMap<SkillId, BTreeMap<PrestigeEffect, f64>>;
    pub fn spent_points(&self, p: &PrestigeProgress<'_>, skill: &SkillId) -> u32;
    pub fn unspent_points(&self, p: &PrestigeProgress<'_>, skill: &SkillId) -> u32;
    /// Race key -> skills with a node locked to that race; both levels sorted by key (BTreeMap), no display order.
    pub fn race_proficiencies(&self) -> BTreeMap<String, Vec<SkillId>>;
    pub fn point_cap(tree: Option<&PrestigeSkillTreeData>, race: &str, race_locked: bool) -> u32;
    pub fn auto_tier_count(tree: Option<&PrestigeSkillTreeData>) -> u32;
    /// A skill without a tree keeps unlimited prestige (PrestigeBoosts.kt:149): returns true.
    pub fn has_reward(&self, p: &PrestigeProgress<'_>, skill: &SkillId) -> bool;
    pub fn cape_scaling_by_skill(&self, p: &PrestigeProgress<'_>) -> BTreeMap<SkillId, u32>;
    pub fn flow_multiplier(&self, p: &PrestigeProgress<'_>, skill: &SkillId, elapsed_ms: u64) -> f64;
}
pub fn node_available_to_race(node: &PrestigeNodeData, race: &str) -> bool;
```

- **Engine integration:** read-only helper of the engine; no command of its own. The `Prestige` and `PurchasePrestigeNode`
  commands (future proposal) call `has_reward`, `point_cap`, `unspent_points` and `node_available_to_race` before
  mutating `PrestigeState`. `PrestigeState` owns the same five fields but is a separate type (decided 2026-12-06): it
  hands out a borrowed `PrestigeProgress` view, and the pure functions never see the mutable state
  (`docs/design/state-model.md`). Views: `PrestigeView` per skill (spent, unspent, cap, tier count, has_reward) and a
  `BonusesView` (active effects per skill) replace `PrestigeViewModel` / `BonusesTab` data. The 31 effects feed
  `modifiers` as sources (see `core/modifiers.md`); session planning reads `effect_totals` once per plan.
- **Content:** `prestige_paths.json` unchanged (list keyed by `skill`, already the `KeyedList` shape in `if-content`).
  Schema change in the Rust type only: `effect` is `PrestigeEffect` (closed, strict; the 31-key code list is
  authoritative). `Content::validate` V16 has to be updated from "the 17 documented effects" to the 31 above, and
  `unlock_recipe` nodes must carry `unlock`. Race keys remain lowercase strings; there is no `races.json` (decided).
  Prestige percentages enter the modifier stack as `Mul(1 + pct / 100)` (decided; see `core/modifiers.md`).
- **Determinism & time:** no RNG; `elapsed_ms` is an argument (the caller derives it from the session timestamps; the
  SDK never reads a clock). `f64` arithmetic follows the Kotlin order: maxima per path, summed in file order of the
  paths; `intervals: u32 = (elapsed_ms as f64 / 60_000.0 / interval) as u32` (a float-to-int `as` cast truncates and
  **saturates** at `u32::MAX`, decided; Kotlin `toInt()` saturates at `Int.MAX_VALUE`, which differs only for absurd
  durations); `pct = (intervals as f64 * rate).min(100.0)`.
- **Text:** none. Node names and tooltips are derived by `if-text` from node `id` by convention (unverified key
  scheme; outside this unit).
- **Persistence:** no new save fields. The five flag fields above move into the SDK's `PrestigeState`; on import they
  are copied unchanged. A saved owned-node id that no longer exists in content is ignored by `active_nodes` and
  `spent_points` (same as Android, which only filters by id) and reported by the import key check.
- **Deviations:**
  1. **Effect keys are an enum, not strings** (requested change; Android: `const val` strings, unknown strings are
     inert). Reason: typo safety and exhaustive matches in `modifiers`. Cost: content with an unknown effect fails to
     load; `PrestigeNodeData.effect` in the existing `if-content` crate changes type.
  2. **`PlayerFlags` becomes `PrestigeProgress`** (requested change): a small **borrowed** struct of exactly the five
     fields used, so the functions are testable without the 390-line flags object. It is **separate from the future
     engine `PrestigeState`**, which owns the data and hands out the view (decided). Cost: two types with the same
     fields; the FFI record `PrestigeProgress` is the owned twin the wrapper fills from `PlayerFlags`.
  3. **Grouping by path index instead of path key.** Android groups by `path.key`; with unique keys per tree (rule V01
     requires it) the result is identical, and the SDK avoids the merge of two same-key paths into one max. Reason:
     simpler, no allocation of a map per call.
  4. **`race_proficiencies` ordering** (decided: sorted map). Android returns races and skills in tree-map (file)
     order; the SDK's tables are sorted `KeyMap`s (ADR 0002), so both levels come out sorted by key. Player-visible: the
     order of the skill list under a race in the character setup sheet. No explicit display order in content.
  5. **`u32` counts, `u64` elapsed, saturating `u32` interval count.** Negative prestige counts or points cannot exist
     (Kotlin would throw in `take(negative)`; irrelevant for valid saves). `unspent_points` uses a saturating
     subtraction. The flow interval count is a `u32` that saturates (decided) instead of Kotlin's `Int`; same result
     for any realistic elapsed time.
  7. **Race is a plain lowercase string key** (decided), no `Race` newtype and no `races.json`; an unknown race simply
     matches no node lock. Same as Android (no trimming, blank = human).
  8. **Skills without a prestige tree keep unlimited prestige** (decided, faithful: `PrestigeBoosts.kt:149`).
  6. **Memoised bulk result.** `effect_totals` computes all skills in one pass for the FFI; the per-call API stays for
     the Rust engine. No numeric difference.
- **Alternatives:**
  - Pre-resolve the tree into a flat lookup (skill -> effect -> [(path, value)] sorted) at content load so
    `effect_total` is a map lookup without walking paths: cheaper per call, more memory; unnecessary while
    `effect_totals` is computed once per plan.
  - Keep effect keys as strings and validate against a vocabulary (looser, closer to Android, matches the
    content-types proposal's "closed vocabularies" stance); **rejected**: the engine matches on them, so a closed
    enum with strict parsing was decided.
  - A `Race` newtype or a `races.json` content table: **rejected** (decided); the race stays a lowercase string key.
  - Use the engine `PrestigeState` directly as the function argument: **rejected** (decided); the pure functions take a
    small borrowed `PrestigeProgress`, the state hands out a view.
  - Return only `effect_total` (30 FFI calls per session start) instead of the bulk record: simpler, but chatty.
- **Parity tests:** (trees from `prestige_paths.json`; values below read from the file, mining tree lines 3-128,
  smithing flow path lines 735-768; no Android test exists, so each case should also be run once through the Kotlin
  object and recorded as a fixture)
  - Auto path: mining, `skillPrestige[mining] = 3`, nothing owned: `effect_total(xp_pct) = 20.0`, `effect_total(yield_pct)
    = 0.0`; `active_nodes` = `[("xp", mining_xp_1), ("xp", mining_xp_2), ("xp", mining_xp_3)]`. Prestige 0 -> `xp_pct = 0.0`; prestige 9
    (more than the 5 tiers) -> `40.0`.
  - Purchased path takes the max, not the last: owned `[mining_yield_1, mining_yield_2, mining_yield_4]` with
    race "human" -> `yield_pct = 35.0` (dwarf node `mining_yield_4` stays active for a human). `per_level_bonus` with owned
    `[mining_race_human_1, mining_race_human_2]` -> `0.05`.
  - Sum over paths (synthetic tree `t`: path `a` nodes `xp_pct` 10, 20; path `b` node `xp_pct` 5; owned `a1, a2, b1`)
    -> `25.0`; owned only `a1` -> `10.0`.
  - Spent/unspent: mining owned `[mining_yield_1, mining_yield_2, mining_gem_1, mining_race_human_1, mining_xp_1]`
    -> `spent = 1 + 2 + 1 + 2 = 6` (the auto id `mining_xp_1` is ignored); `points_earned = 10` -> `unspent = 4`;
    `points_earned = 5` -> `0` (floored).
  - Point cap (mining, non-auto costs: yield 1+2+4+3+4 = 14, gem 1+2+3 = 6, race_human 2+3 = 5): `point_cap(race human,
    locked=false) = 25`; human ironman `= 18`; dwarf ironman `= 20`; `auto_tier_count = 5`; `point_cap(None, ...) = 0`;
    `auto_tier_count(None) = 0`.
  - `has_reward` (mining): earned 25 and prestige 5 -> `false`; earned 24 -> `true`; earned 25 and prestige 4 ->
    `true`; human ironman with earned 18 and prestige 5 -> `false` while the same state without ironman -> `true`;
    skill without tree -> `true`.
  - Race normalisation: `""`, `"  "` -> `human`; `"ELF"` -> `elf`; `" Elf"` -> `" elf"` (no trim, as Android).
  - `race_proficiencies`: contains `human -> [... mining ...]` and `dwarf -> [... mining ...]`; each skill at most once
    per race.
  - Flow (smithing, owned `smithing_flow_1..5`: `flow_rate` max 3.0, `flow_interval_reduction` max 20.0 -> interval 40
    min): `elapsed 0 -> 1.0`; 60 min -> `intervals = 1` -> `1.03`; 480 min -> `12` -> `1.36`; 1440 min -> `36 * 3 = 108`
    capped at 100 -> `2.0`; no flow nodes owned -> `1.0`; `flow_rate` only (interval 60): 480 min -> `8` intervals.
    Compare `f64` results bit for bit against the Kotlin run; expected literals to 1e-12.
  - `cape_scaling_by_skill`: only skills whose `cape_scaling` total truncates to `> 1` appear (value 1.9 -> excluded,
    2.0 -> 2).
  - Content: every `effect` in `prestige_paths.json` parses as `PrestigeEffect` (fails today if any key is outside the 31).
  - Decided 2026-12-06: strict parsing: a synthetic tree with `"effect": "xp_bonus"` (not one of the 31) fails
    validation; all 31 keys round-trip through serde; `race_proficiencies()` iterates races and skills in sorted order;
    flow interval count saturates: `elapsed_ms = u64::MAX` with `rate > 0` gives `pct = 100.0` (multiplier `2.0`) and does
    not panic; a skill without a tree has `has_reward = true` and `effect_total = 0.0`; `PrestigeProgress` built from
    borrowed maps does not allocate (no `clone` of the maps in the call path, checked by type).
  - Indirect Android coverage: tests that build `BoostRepository` (`SessionAlarmTest`, `SaveRoundTripTest`,
    `BacklogFoodReservationTest`, others) run unchanged but do not assert prestige numbers.

## Open questions

- **Documents outside `proposals/` that should change** (the code list `PrestigeBoosts.kt:23-53` is authoritative):
  `docs/proposals/core/content-types.md` rule **V16** (replace "the 17 documented effects" by the 31 keys; and the
  `PrestigeNodeData` row of the type table); the `PrestigeNodeData` doc comment in `crates/if-content/src/schema/world.rs`
  (lines 175-179 list 17 effects and `effect` is still `String`); `docs/design/state-model.md` (`PrestigeState` hands out
  a borrowed `PrestigeProgress` view); `docs/design/persistence.md` (race stays a lowercase string; no `races.json`);
  `docs/design/bindings.md` (saturating FFI conversion). Searched `docs/` of the desktop repository for the 17-effect list
  (`docs/sdk` included): no other occurrence. The Android KDoc `PrestigeData.kt:8-27` lists only 17 effects and should be
  corrected by the integrator at replacement (documentation only).
- **`flow_elapsed_ms`** (streak of earlier sessions, `BoostRepository.kt:137-140`) is session logic, not tree math: it
  belongs to the sessions proposal; noted here because `flow_multiplier` needs its result.

## Decision log

- `2026-12-06` — open: proposal written against Android `acb5e30`. Effect-count (31), node counts (79) and the mining
  and smithing tree values were read from the sources and JSON by search, not by a parser run.
- `2026-12-06` — adapted: authors answered the open questions. (3) Unsigned core types, saturating FFI. (5)
  `PrestigeEffect` is a closed 31-key enum in `if-content` with strict parsing (unknown key = validation error); the code
  list is authoritative; documents to correct are listed under Open questions. (6) `PrestigeProgress` is a small borrowed
  input struct, separate from the future engine `PrestigeState` (which hands out a view); race stays a lowercase string key
  ("human" when unset), no `races.json`; `race_proficiencies` returns a sorted map; the flow interval count is a saturating
  `u32`; skills without a prestige tree keep unlimited prestige; prestige percentages compose as `Mul(1 + pct/100)`.
  Still open: `flow_elapsed_ms` belongs to the sessions proposal.
- `2026-12-06` — implemented `if-core::skills::prestige_boosts`: `PrestigeProgress` (borrowed), `PrestigeBoosts` with `active_nodes`, `effect_total` (max per path, summed over paths, `f64`), `effect_totals`, `spent_points`, `unspent_points` (saturating), `race_proficiencies` (sorted), `point_cap`, `auto_tier_count`, `has_reward` (no tree: true), `cape_scaling_by_skill` (kept above 1), `flow_multiplier` (interval floor 10 min, saturating `u32` interval count, cap +100%), `player_race` and `node_available_to_race`. Tests over the shipped `prestige_paths.json` (mining, smithing flow). Not wired as a modifier source yet (`Mul(1 + pct/100)` comes with the sources). The shipped content has no `cape_scaling` node, so that function is only checked on empty input.
