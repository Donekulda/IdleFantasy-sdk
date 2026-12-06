# Proposal: ToolEfficiency (tool tier efficiency and crafting duration)

- **Decision:** adapted (2026-12-06, see Decision log)
- **Fidelity:** adapted
- **Reference:** IdleFantasy-android @ `acb5e30`

## Origin

- **Source:** `app/src/main/kotlin/com/fantasyidler/util/ToolEfficiency.kt:8-91` (two extension functions on
  `GameDataRepository`); data `app/src/main/assets/data/equipment.json` (the `*_efficiency` and `requirements` fields) and
  `recipes/smithing.json`, `recipes/cooking.json`, `logs.json` (`level_required`). No dedicated Android test exists
  (`app/src/test` references `toolEfficiency` only as a parameter name, `IsleQueueGuardsTest.kt:20-45`); the heirloom branch
  is covered through `HeirloomStatsTest.kt` for `HeirloomStats.resolve`.
- **Kind:** function (Kotlin extension functions over the data repository; logic is pure).
- **Purpose:** how much faster (or richer) a skill session is with the tool the player has equipped, compared with the tool's
  own tier and the tier of the thing being worked: a better pickaxe on a low-tier ore is worth more.
- **Behaviour:**
  1. `TOOL_TIERS = [1, 15, 30, 55, 70, 85]` (`:8`); `tierIndex(level) = indexOfLast { it <= level }.coerceAtLeast(0)` (`:10`):
     levels 1..14 -> 0, 15..29 -> 1, 30..54 -> 2, 55..69 -> 3, 70..84 -> 4, 85+ -> 5, below 1 -> 0.
  2. `toolEfficiency(itemKey, slot, resourceLevelRequired = 0, skillLevels = {}, heirloomXp = {}) : Float` (`:22-65`):
     - `itemKey == null` or not in `equipment` -> `1.0f` (`:29-30`).
     - If the entry is an heirloom, the entry is first resolved with `HeirloomStats.resolve(raw, heirloomXp[itemKey] ?: 0L,
       skillLevels[raw.heirloomSkill] ?: 1)` (`:31-33`; see `combat/heirloom-stats.md`).
     - `base` = the efficiency field matching the slot (`pickaxe` -> `miningEfficiency`, `axe` -> `woodcuttingEfficiency`,
       `fishing_rod` -> `fishingEfficiency`, `hoe` -> `farmingEfficiency`, `hammer` -> `smithingEfficiency`, `tinderbox` ->
       `firemakingEfficiency`, `grappling_hook` -> `agilityEfficiency`, `frying_pan` -> `cookingEfficiency`, `lockpick` ->
       `thievingEfficiency`), `?: 1.0f` when the field is null; any other slot -> `1.0f` (`:34-45`).
     - `resourceLevelRequired <= 0` -> return `base` (`:46`). So the bare efficiency (used for display and for farming)
       carries no tier bonus.
     - Otherwise the skill of the slot is looked up (`pickaxe` mining, `axe` woodcutting, `fishing_rod` fishing, `hammer`
       smithing, `tinderbox` firemaking, `grappling_hook` agility, `frying_pan` cooking, `lockpick` thieving; **`hoe` has no
       entry and returns `base`**, `:47-57`).
     - Tool tier level: for an heirloom `min(skillLevels[heirloomSkill] ?: 1, HeirloomStats.GATE_LEVEL = 85)` ("acts as the
       tier its wielder can wield", `:58-61`); otherwise the item's `requirements[skillKey] ?: 1`.
     - `tierDiff = tierIndex(toolReqLevel) - tierIndex(resourceLevelRequired)`; result `base * (1.0f + 0.25f * tierDiff)` when
       `tierDiff > 0`, else `base` (`:63-64`, all `Float`). A tool below the resource tier is **not** penalised.
  3. `craftDurationEfficiency(skillName, activityKey, equipped, skillLevels, heirloomXp) : Float` (`:73-91`): only three
     crafting skills shorten their sessions: smithing (recipe `levelRequired` from `smithingRecipes`, hammer slot), cooking
     (`cookingRecipes`, frying pan) and firemaking (`logs`, tinderbox); each calls `toolEfficiency(equipped[slot], slot,
     recipeLevel, ...)`, a missing recipe/log gives `1.0f`, every other skill gives `1.0f`.
  4. The prestige per-level and `tool_eff_pct` bonuses are multiplied on **outside** this function:
     `toolEfficiency(...) * boostRepo.toolEffMultiplier(skill, flags, level)` (`QueuedSessionStarter.kt:552,579,603`,
     `BoostRepository.kt:146-148`).
- **Inputs / data:** `GameDataRepository.equipment`, `smithingRecipes`, `cookingRecipes`, `logs`; the equipped map
  (`Map<String, String?>`, slot -> item key); skill levels (`Map<String, Int>`); `PlayerFlags.heirloomXp`.
  Constants `EquipSlot.*` and `Skills.*` are in `PlayerModels.kt:725-775, 781-817`.
- **State & side effects:** none.
- **Callers (58 search matches in 9 files, including the definitions):** `QueuedSessionStarter.kt:552,579,603,638,658,680,799,812,988-990`;
  `WorkerQueuedSessionStarter.kt:122,137,152,166,176,229,236,276`; `SkillsViewModel.kt:249-257,272,277,475,500,524,546,831,850,898,1008-1022`
  (22 uses; the nine per-slot efficiencies at `:249-257` use `resourceLevelRequired = 0`); `ExpeditionsViewModel.kt:79-81,160-162`;
  `WorkerSkillsViewModel.kt:131-133`; `FarmingRepository.kt:141` (hoe); `CraftingViewModel.kt:468` and `HomeViewModel.kt:522`
  (`craftDurationEfficiency`).
- **Platform coupling:** the extension receiver is `GameDataRepository` (Hilt singleton); otherwise none.

## Proposal

- **Target:** `if-core`, module `modifiers::tool` (`sdk/crates/if-core/src/modifiers/tool.rs`), as requested and per the
  mapping table (`util/ToolEfficiency` -> `modifiers/`). Depends on `modifiers::heirloom`, `skills::xp` and the content
  tables `equipment`, `smithing`, `cooking`, `logs`.
- **Replaces:**
  - **Adoption step:** step 1 for the pure function (with the heirloom unit); it is consumed by session planning, so the 19
    matches in `QueuedSessionStarter`/`WorkerQueuedSessionStarter` disappear at step 3. Needs first: `modifiers::heirloom`,
    the folded `tool_efficiency` modifiers with their skill scope (`core/modifiers.md`), and a content handle with the
    equipment table (the SDK copy suffices at step 1).
  - **Removed from Android:** `ToolEfficiency.kt:8-91` becomes two thin extension functions with the unchanged signatures;
    `TOOL_TIERS`, `tierIndex`, the efficiency-field `when` (`:34-45`), the slot-to-skill `when` (`:47-57`) and the arithmetic
    are deleted. The slot string is mapped to a skill by a nine-entry `when` that **stays in the Kotlin wrapper** (the SDK
    knows only skills and scopes, not tool slots).
  - **Stays in Android:** the `* boostRepo.toolEffMultiplier(...)` multiplication at the call sites (until the modifier
    stack takes over, `core/modifiers.md`), the `if (flags.onElderIsle) 1.0f else ...` guards, `isElder` checks and the
    choice of `mainlandLevels` (rules of the isle, not of the tool), and all UI formatting of efficiency values.
  - **Kotlin-facing surface:** (revised 2026-12-06: scope-driven, no slot enum crosses the boundary) one query record, a
    single call and a bulk call so the nine-slot screens do one crossing:

```kotlin
// Generated by UniFFI (package uniffi.if_ffi)
data class ToolQuery(
    val itemKey: String?,                  // the equipped item to evaluate (Android: equipped[slot])
    val skill: String,                     // the skill being worked: selects the skill-scoped tool_efficiency modifier
    val resourceLevelRequired: Int?,       // null: no tier bonus (decision 7: Option<u32>); the wrapper maps Android's 0 to null
    val skillLevels: Map<String, Int>,     // missing skill = level 1
    val heirloomXp: Map<String, Long>,     // missing item = 0
)
class ContentHandle {
    // Tier-adjusted value of the item's skill-scoped tool_efficiency modifier for `skill`; 1.0 when absent
    fun toolEfficiency(query: ToolQuery): Float
    // all nine tool skills at once (SkillsViewModel.kt:249-257): every equipped item, per-skill resource level (missing = none)
    fun toolEfficiencies(equippedKeys: List<String>, resourceLevels: Map<String, Int>,
                         skillLevels: Map<String, Int>, heirloomXp: Map<String, Long>): Map<String, Float>   // key = skill
    fun craftDurationEfficiency(skill: String, activityKey: String, equippedKeys: List<String>,
                                skillLevels: Map<String, Int>, heirloomXp: Map<String, Long>): Float
}

// app wrapper, package com.fantasyidler.util (unchanged signatures; the slot -> skill `when` stays here)
fun GameDataRepository.toolEfficiency(itemKey: String?, slot: String, resourceLevelRequired: Int = 0,
        skillLevels: Map<String, Int> = emptyMap(), heirloomXp: Map<String, Long> = emptyMap()): Float {
    val skill = when (slot) { "pickaxe" -> "mining"; "axe" -> "woodcutting"; "fishing_rod" -> "fishing"; "hoe" -> "farming"
        "hammer" -> "smithing"; "tinderbox" -> "firemaking"; "grappling_hook" -> "agility"; "frying_pan" -> "cooking"
        "lockpick" -> "thieving"; else -> return 1.0f }
    val resource = if (skill == "farming") null else resourceLevelRequired.takeIf { it > 0 }   // Android: no tier bonus for the hoe
    return handle.toolEfficiency(ToolQuery(itemKey, skill, resource, skillLevels, heirloomXp))
}
```

  - **Time convention:** an efficiency is a speed multiplier (`2.0` = twice as fast); a duration is `base / speed`. The
    same convention holds for tools and for the `session_duration` modifier kind (decision 12, `core/modifiers.md`).
    Android's `craftDurationEfficiency` consumers (`CraftingViewModel.kt:468`, `HomeViewModel.kt:522`) already divide
    by the efficiency (reading only: unverified), so nothing flips here.

  - **Call-site changes:** none at step 1 (the extension keeps its signature; an unknown slot string still gives `1.0f`
    via the wrapper's slot `when`; the hoe keeps Android's "no tier bonus" because the wrapper passes `null` for farming). Optional improvement: `SkillsViewModel.kt:249-257` and `ExpeditionsViewModel.kt:79-81,160-162`
    switch to `toolEfficiencies` (one crossing instead of nine). At step 3 the whole family of calls in
    `QueuedSessionStarter.kt` / `WorkerQueuedSessionStarter.kt` is replaced by the session planner and the
    `toolEffMultiplier` factor by a modifier source.
  - **Behaviour change for players:** none.
  - **Data migration:** none. Reads existing equipped items, skill levels and `heirloom_xp`.
- **Shape:**

```rust
// if-core/src/modifiers/tool.rs
// Small tables are Rust constants in if-core (decision 7); move one to content only when a need appears.
pub const TOOL_TIERS: [u32; 6] = [1, 15, 30, 55, 70, 85];     // the last tier equals heirloom::GATE_LEVEL by design, not derived
pub const TIER_BONUS_PER_STEP: f32 = 0.25;

/// There is NO `ToolSlot` enum and no slot -> skill table in the SDK (decided 2026-12-06): the rule is driven by the
/// modifier's scope, not by the slot the item sits in. Android's `when (slot)` tables (`ToolEfficiency.kt:34-57`) are gone;
/// the slot -> skill mapping of the nine call sites lives in the Kotlin wrapper.

pub fn tier_index(level: u32) -> usize;                       // partition_point over TOOL_TIERS, min 0

pub struct ToolQuery<'a> {
    pub item: Option<&'a ItemId>,                             // the equipped item to evaluate
    pub skill: &'a SkillId,                                   // the skill being worked
    /// None = no tier bonus (decision 7). Android passes literal 0 / `?: 0`; the wrapper maps 0 to None.
    pub resource_level_required: Option<u32>,
    pub skill_levels: &'a BTreeMap<SkillId, u32>,             // missing = 1
    pub heirloom_xp: &'a BTreeMap<ItemId, Xp>,
}
/// Scope-driven tier rule (decided 2026-12-06). Looks at the item's `tool_efficiency` modifiers:
/// - a modifier scoped to `Skill(q.skill)`: `base` = its value (op `mul`, default 1.0 when the item has none); with
///   `Some(resource)` the tier difference is `tier_index(item.requirements[skill] ?? 1) - tier_index(resource)`, and when it
///   is positive the value is `base * (1.0 + 0.25 * diff)`. The item's OWN `requirements[skill]` is the tier requirement
///   (replaces Android's slot -> skill table and efficiency-field `when`);
/// - a GLOBAL-scoped modifier (e.g. a ring that speeds up everything) gets NO tier bonus and is not this function's
///   concern: it stays in `gear_modifiers` and enters the stack unchanged;
/// - heirloom tools: the entry is first resolved (`modifiers::heirloom::resolve`); the tier requirement is the wielder's
///   level in the item's own `heirloom_skill`, capped at `GATE_LEVEL` (85), instead of `requirements[skill]`
///   ("acts as the tier its wielder can wield", `ToolEfficiency.kt:58-61`). The rule applies to the heirloom's
///   skill-scoped modifier exactly like any other; a global-scoped heirloom modifier gets no tier bonus.
/// The tier bonus applies ONLY to `tool_efficiency`, never to other kinds (decision 12). Elder Isle / ironman guards are
/// NOT inside this function: they stay in `ModifierStack` via `ModifierContext` (decision 7).
pub fn tool_efficiency(equipment: &Table<EquipmentData>, q: &ToolQuery<'_>) -> f32;

/// Planner entry for working skill S: for every equipped item, the tier-adjusted skill-scoped `tool_efficiency` terms as
/// `Gear` `Mul` modifiers (provenance `Item`). The planner pushes THESE and calls
/// `gear_modifiers(equipped, Some(S))`, which leaves exactly those entries out, so nothing is applied twice.
pub fn tool_modifiers<'c>(equipment: &'c Table<EquipmentData>, equipped: &[&'c ItemId], skill: &SkillId,
    resource_level_required: Option<u32>, skill_levels: &BTreeMap<SkillId, u32>, heirloom_xp: &BTreeMap<ItemId, Xp>)
    -> Vec<Modifier>;

pub fn craft_duration_efficiency(content: &Content, skill: &SkillId, activity_key: &str,
    equipped: &[&ItemId], skill_levels: &BTreeMap<SkillId, u32>, heirloom_xp: &BTreeMap<ItemId, Xp>) -> f32;
```

**No double count (decided 2026-12-06).** When working skill S, the planner takes the tier-adjusted values of the
skill-scoped `tool_efficiency` modifiers for S (`tool_modifiers`); `gear_modifiers(equipped, Some(S))` leaves exactly those
entries (kind `tool_efficiency`, scope `Skill(S)`) out; every other modifier, global ones included, enters the stack
unchanged. Worked example: efficiency 2.0 with tier difference 2 gives `2.0 x (1 + 0.25 x 2) = 3.0`, not `6.0`.

- **Engine integration:** read by the session planner for gathering, thieving, agility, firemaking, smithing, cooking and
  farming plans (`tool_modifiers` = the skill-scoped gear part of the plan's efficiency, the rest of the gear comes from
  `gear_modifiers(equipped, Some(skill))`; the modifier stack multiplies the prestige and pet parts, `core/modifiers.md`)
  and by `craft_duration_efficiency` when the planner computes a
  crafting session length. Views: `SkillActivityView.tool_efficiency` for the nine-slot display
  (`SkillsViewModel.kt:249-257`). No command, no event, no state written.
- **Content:** `equipment.json` (`requirements`, `heirloom_*`, and the efficiency data), `recipes/smithing.json`,
  `recipes/cooking.json`, `logs.json` as in `if-content`. Schema change (decided 2026-12-06): the nine `*_efficiency`
  fields are **folded at load** into the generic `modifiers` list as `tool_efficiency` entries (`skill` = the field's skill,
  `op` = `mul`, `value` = the efficiency; heirlooms as `base`/`max`), exactly like `requires`/`traits` in ADR 0002, so the Android
  JSON stays importable; the legacy fields are not written back. Rule V08 (an heirloom tool has exactly one
  `tool_efficiency` modifier) and V09 are prerequisites; the duplicate `(kind, scope, op)` rule of `core/modifiers.md` makes
  a legacy field plus an equivalent explicit entry an error. The tier table and the 0.25 step are rule constants, not
  content (decision 7; see Alternatives).
- **Determinism & time:** none (no RNG, no clock). `f32` throughout with the Kotlin order `base * (1.0 + 0.25 * diff)`;
  `diff` is converted to `f32` before the multiply. The folded `f64` content value is converted to `f32` first (a test
  checks `(x as f64) as f32` equals the direct `f32` parse for every shipped value). The modifier stack composes in `f64`
  and only these tool/heirloom paths keep `f32` internally (decision 13). Time convention: efficiency is a speed multiplier
  (`2.0` = twice as fast; duration = base / speed), the same as the `session_duration` kind.
- **Text:** none.
- **Persistence:** none.
- **Deviations:**
  1. **Scope-driven, not slot-driven** (decided 2026-12-06; replaces the earlier `ToolSlot` enum). The kind
     `tool_efficiency` is selected by its modifier scope (one skill or global), not by the slot the item sits in. The
     `+0.25` per tier is computed only for a skill-scoped modifier, using the item's own `requirements[skill]`; a
     global-scoped modifier (a ring speeding up everything) gets no tier bonus. Replaces Android's `when (slot)` slot-to-skill
     and efficiency-field tables (`ToolEfficiency.kt:34-57`). No behaviour change for shipped content (each tool carries
     exactly one skill-scoped entry). The slot -> skill mapping for the nine Android call sites stays in the Kotlin wrapper.
  2. **No slot table at all in the SDK**: the three parallel `when`s (`ToolEfficiency.kt:34-57`, `:80-90`, and
     `HeirloomStats.slotForSkill`) disappear instead of becoming one table. `craft_duration_efficiency` multiplies the
     skill-scoped terms of **all** equipped items instead of reading only the hammer / pan / tinderbox slot; identical for
     shipped content (only that tool carries the scoped entry), and a mod's second scoped item now also counts.
  2a. **Farming/hoe parity is the wrapper's job.** Android never tier-adjusts the hoe (`:47-57` has no farming entry); the
     SDK would, if a caller passes a resource level for farming. The wrapper therefore passes `null` for farming.
     Whether the SDK planner should tier-adjust farming tools is not decided here (it follows Android: no).
  3. **`craft_duration_efficiency` takes `Content`**, not a repository; recipe lookups are table gets.
  4. **Bulk call** `toolEfficiencies` (no Android equivalent). Same numbers, fewer boundary crossings.
  5. **Efficiency read from the generic `modifiers` list** instead of nine fields (decided, decision 11). Same value for
     every shipped item (the fold is lossless); a mod can now author a global or other-kind gear boost that is **not**
     tier-adjusted (a global `tool_efficiency` applies to every skill, unchanged).
  5a. **No double count by construction** (decided 2026-12-06): the planner uses the tier-adjusted skill-scoped terms and
     `gear_modifiers` omits exactly those; see Shape.
  6. **`resource_level_required: Option<u32>`** (decided) instead of `Int` with `<= 0` meaning none; the wrapper maps 0 to
     `null`, so the nine Android call sites keep passing 0.
  7. **Elder Isle and ironman guards stay out of this function** (decided): they live in `ModifierStack` through
     `ModifierContext`; `if (flags.onElderIsle) 1.0f else ...` at the call sites disappears at step 3, not here.
  8. **The tier bonus applies only to the `tool_efficiency` kind** (decided): Android has no other tool boosts, so no
     behaviour change; any new gear boost of another kind never receives `+0.25 per tier`.
- **Alternatives:**
  - Put `TOOL_TIERS` and the 0.25 step in content (`tool_tiers.json`) so mods can retier; they are balance data shared
    with the displayed tier labels, but Android hard-codes them and no content schema exists. **Rejected** (decision 7).
  - Pre-compute a `tool_tier` per resource at load (ore, tree, fish, log, recipe) instead of comparing levels at query
    time: faster only for very hot loops; the function is called a handful of times per plan.
  - Penalise tools below the resource tier (Android does not): a rules change, out of scope for a faithful port.
  - Merge `tool_efficiency` into the modifier stack as `ModifierKind::ToolEfficiency` sources (gear, prestige, pet,
    heirloom) once `core/modifiers.md` is accepted; the function would then be the "gear" source only. **Taken in part**
    (decisions 11-13): the efficiency data now lives in the generic gear modifiers; the tier-adjusted function stays because
    the tier bonus depends on the resource level, which a context-free `gear_modifiers(equipment)` cannot know.
  - Keep the slot-driven rule (a `ToolSlot` enum with slot -> skill and slot -> efficiency-field tables, first draft):
    **rejected** (decided 2026-12-06); a scope on the modifier says the same thing in data, and an item in any slot (a
    ring) can carry a skill-scoped or global efficiency.
  - Tier-adjust global-scoped modifiers too: **rejected** (decided); a global boost has no single skill whose
    `requirements` could give a tier.
- **Parity tests:** (no Android test exists; the Kotlin extension should be run once over the fixtures and the values
  recorded)
  - Tier table: `tier_index` of `0, 1, 14 -> 0`; `15, 29 -> 1`; `30, 54 -> 2`; `55, 69 -> 3`; `70, 84 -> 4`; `85, 99, 200 -> 5`.
  - Synthetic tool (`mining_efficiency = 2.0`, `requirements {mining: 30}`, not an heirloom): resource level `0` -> `2.0`
    (no tier bonus); `1` and `14` -> `3.0` (diff 2); `15` -> `2.5` (diff 1); `30` -> `2.0`; `55` -> `2.0` (below-tier tool, no penalty).
  - Missing or unknown item key -> `1.0`; item without a `tool_efficiency` modifier for the queried skill -> `1.0` base; a
    hoe with a farming-scoped modifier: through the Kotlin wrapper (`slot = "hoe"`, resource level 60) -> the bare base,
    because the wrapper passes `null` for farming; calling the SDK directly with `Some(60)` and `requirements {farming: 85}`
    would tier-adjust (not Android; documented in Deviation 2a).
  - Scope (decided 2026-12-06): worked example, efficiency `2.0` scoped to mining, requirement `mining 30`, resource level
    `1`: tier difference 2 -> `2.0 x (1 + 0.25 x 2) = 3.0`; through the planner the stack holds exactly **one** Gear term
    of `3.0` for mining (the tier-adjusted one), and `gear_modifiers(equipped, Some(mining))` omits the raw `2.0` entry, so
    the result is `3.0`, never `6.0`. A global-scoped `tool_efficiency 1.5` on a ring: no tier bonus, `gear_modifiers`
    keeps it, and the mining stack is `3.0 x 1.5 = 4.5`. A fishing-scoped entry on the same pickaxe is skipped as
    `OtherScope` when working mining. `gear_modifiers(equipped, None)` omits nothing. Two equipped items with a
    mining-scoped entry each get their own tier from their own `requirements.mining` (`tool_modifiers` returns two terms).
  - Heirloom with scope: the heirloom pickaxe's mining-scoped entry takes its tier from `min(wielder mining level, 85)`
    (the values above); a synthetic heirloom ring with a global-scoped base/max `tool_efficiency` gets no tier bonus at any
    skill or resource level and its resolved value enters the stack unchanged.
  - Heirloom pickaxe (`mining_efficiency 5.25`, base `1.25`) with `heirloom_xp = 13_034_431`: skill level 85, resource level 1
    -> `5.25 * (1 + 0.25 * 5) = 11.8125`; skill 99, resource 70 -> tool level `min(99, 85) = 85`, diff 1 -> `6.5625`; skill 99,
    resource 85 -> `5.25`; skill 1 -> efficiency `1.25` (gate fraction `1/85` times item fraction 1.0: value recorded from
    Kotlin) and tier index 0, so no tier bonus.
  - `craft_duration_efficiency`: smithing with a hammer (`smithing_efficiency 2.0`, requirement `smithing 30`) on a recipe of
    level 1 -> `3.0`; cooking, firemaking analogously with `cookingRecipes`/`logs`; unknown recipe key or any other skill
    (`fletching`, `crafting`) -> `1.0`; no tool equipped -> `1.0`.
  - Decided 2026-12-06: loading `equipment.json` folds every `*_efficiency` field into a `tool_efficiency` modifier whose
    value equals the legacy field (for all items that carry one) and the folded result of `tool_efficiency()` equals the
    pre-fold Android arithmetic bit for bit over the sweep below; `resource_level_required = None` returns the bare base,
    `Some(1)` and `Some(14)` give the same tier index 0 (no bonus for a tier-0 resource on a tier-0 tool); `Some(0)` behaves
    as tier 0 (not as none: the wrapper, not the SDK, maps Android's 0 to None); a `tool_efficiency` modifier on a
    non-tool item, a global-scope one, or any other kind never receives a tier bonus; Elder Isle context leaves
    `tool_efficiency()` unchanged (the stack, not this function, drops the term).
  - Sweep: for the 9 tool skills, every equipment entry with a skill-scoped `tool_efficiency` entry, resource levels `{0, 1, 15, 30, 55, 70, 85, 99}`, skill
    levels `{1, 40, 99}` and heirloom XP `{0, 101_333, 13_034_431}`, compare with a Kotlin dump bit for bit.
  - Android tests: none to run unchanged; `HeirloomStatsTest` covers the resolve step this function calls; `IsleQueueGuardsTest`
    passes `toolEfficiency = 1.5f` to a queue guard and is unaffected.

## Open questions

- **Ordering with prestige.** Closed by the composition rule (decision 13, `core/modifiers.md`): the tier-adjusted gear
  efficiency and the prestige `Mul(1 + (tool_eff_pct + per_level_bonus * level)/100)` are both `mul` terms, multiplied in
  source-rank order and rounded to 9 decimals; nothing left to decide here.
- **Documents outside `proposals/` that should change:** `docs/proposals/core/content-types.md` (`EquipmentData` row: the nine
  `*_efficiency` fields are legacy, folded into `modifiers` at load; typed `EquipSlot`); `docs/design/content-and-text.md`
  (folding of legacy fields, next to the `requires`/`traits` folding of ADR 0002); the gear model is recorded in
  [ADR 0003](../../architecture/decisions/0003-equipment-modifiers-tags-and-sets.md) and specified in
  `docs/design/equipment-modifiers-and-sets.md`;
  `docs/design/bindings.md` (saturating conversion, `Option<u32>` becoming a Kotlin `Int?`); `docs/domains/skills/rules.md`
  (tier table and `0.25` step) once implemented.

## Decision log

- `2026-12-06` — open: proposal written against Android `acb5e30`. Tier arithmetic and the call-site inventory were read, not
  executed; the heirloom numbers are hand-computed and must be confirmed against a Kotlin run.
- `2026-12-06` — adapted (fidelity changed from faithful to adapted): authors answered the open questions. (3) Unsigned
  core types, saturating FFI. (7) Tier table, `0.25` step and heirloom gate level are Rust constants in `if-core`; the Elder
  Isle and ironman guards stay outside `tool_efficiency` (in `ModifierStack` via `ModifierContext`);
  `resource_level_required` is `Option<u32>`. (8) `EquipSlot` is a closed enum (19 shipped values), `ToolSlot` a subset of
  `EquippedSlot`. (11) The nine `*_efficiency` fields fold into the generic `modifiers` list at load. (12) The tier bonus
  applies only to the `tool_efficiency` kind; time boosts are speed multipliers (duration = base / speed). New open question:
  the double count between `gear_modifiers` and `tool_efficiency`.
- `2026-12-06` — adapted (decision value unchanged; **revises decision 8's `ToolSlot` and the tier rule**): authors made
  the `tool_efficiency` kind scope-driven, not slot-driven. A modifier has a scope of one skill or global; the `+0.25` per
  tier is computed only for a skill-scoped modifier using the item's own `requirements[skill]` (replacing Android's
  `when (slot)` tables); a global-scoped one (a ring speeding up everything) gets no tier bonus. The `ToolSlot` enum,
  `efficiency_skill` and `tier_skill` are removed from the SDK; the slot -> skill `when` stays in the Kotlin wrapper.
  **Double count closed:** for working skill S the planner takes the tier-adjusted value of the skill-scoped modifier(s) for S
  and `gear_modifiers(equipped, Some(S))` leaves exactly those entries out; all other modifiers, global ones included, enter
  the stack unchanged. Worked example: 2.0 with tier difference 2 = `2.0 x (1 + 0.25 x 2) = 3.0`, not 6.0. Heirloom tools keep
  their own rule: the tier requirement is the wielder's level in the item's `heirloom_skill`, capped at the gate level (85),
  applied to the heirloom's skill-scoped modifier; global heirloom modifiers get no tier bonus. ADR 0003 records the model.
- `2026-12-06` — implemented `if-core::modifiers::tool`: `TOOL_TIERS`, `tier_index`, `ToolQuery`, `tool_efficiency`, `tool_modifiers` (tier-adjusted `Gear` `Mul` terms, paired with `gear_modifiers(.., Some(skill))`) and `craft_duration_efficiency` (smithing, cooking, firemaking; product over all equipped tools). Scope-driven, `f32` in Kotlin's order; a planner stack of tool 2.0 (tier diff 2) and a global 1.5 resolves 4.5. Heirloom pickaxe cases (11.8125, 6.5625, 5.25) are tests.
