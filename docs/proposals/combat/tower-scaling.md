# Proposal: TowerScaling (Infinite Tower floors and enemy scaling)

- **Decision:** adapted (2026-12-06, see Decision log)
- **Fidelity:** adapted
- **Reference:** IdleFantasy-android @ `acb5e30`

## Origin

- **Source:** `app/src/main/kotlin/com/fantasyidler/simulator/TowerScaling.kt:12-64`; the duplicated floor-dungeon
  builders `QueuedSessionStarter.kt:1316-1326` and `TowerViewModel.kt:237-247`; enemy data
  `app/src/main/assets/data/enemies.json` (the tier enemies) and `data/json/EnemyData.kt` / `DungeonData.kt`. No Android
  test references `TowerScaling` (searched `app/src/test`).
- **Kind:** function plus hard-coded content table (floor tiers).
- **Purpose:** decides which enemies fight on a given Infinite Tower floor and how much tougher they get on very high
  floors, so the session simulation and the live combat banner use the same numbers (the KDoc cites issue #1494: the banner
  once used unscaled HP and its kill estimate sawtoothed).
- **Behaviour:**
  1. `FLOOR_TIERS` (`TowerScaling.kt:14-21`): six floor ranges mapped to weighted enemy spawns (`EnemySpawn(enemy, weight)`):
     1-20 `goblin 40, skeleton 30, zombie 30`; 21-40 `orc_warrior 40, dark_wizard 30, bandit 30`; 41-60 `cave_troll 35,
     shadow_beast 35, demon 30`; 61-80 `forge_demon 35, shadow_assassin 35, abyssal_leech 30`; 81-100 `void_stalker 35,
     void_guardian 35, abyssal_lord 30`; 101-`Int.MAX_VALUE` `void_archon 35, eternal_sentinel 35, abyssal_lord 30`.
  2. `tierFor(floor)` returns the first range containing `floor`, else the **last** tier (`:23-25`): so floor 0 or a
     negative floor also gets the 101+ tier (a quirk; real floors are >= 1: `QueuedSessionStarter.kt:1316` is only called with
     the next floor, and `PlayerFlags.towerCurrentFloor = 0` means "not started", `PlayerModels.kt:253-254`).
  3. `scalingProgress(floor) : Float` = 0 for `floor <= 100`, else `(floor.coerceIn(101, 250) - 100) / 150f`
     (`:28-29`); `hpScalingMult = 1f + progress * 9f` (`:31`, so x10 at floor 250); `statScalingMult = 1f + progress * 0.3f`
     (`:33`, so x1.3 at floor 250). All `Float`.
  4. `scaledEnemies(floor, enemies)` (`:42-63`): for `floor <= 100` returns the map unchanged. Otherwise returns a **copy
     of the whole enemy map** in which only the enemies of `tierFor(floor)` are replaced by a copy with
     `hp = (hp * hpMult).toInt().coerceAtLeast(1)`, `attackBonus`/`strengthBonus` and the four defences
     `(x * statMult).toInt()` (truncation toward zero). Levels (`attack_level`, ...) are untouched.
  5. Floor dungeon (duplicated in two classes): `name = "tower_floor_$floor"`, `recommendedLevel = (floor * 2).coerceAtMost(200)`,
     `encounterRate = 0.65`, `enemySpawns = tierFor(floor)`; localised `displayName`/`description` come from string resources
     (`QueuedSessionStarter.kt:1316-1323`, `TowerViewModel.kt:237-244`).
  6. UI strength label: `enemyStrengthPct = ((hpScalingMult(towerCurrentFloor) - 1f) * 100).roundToInt()` (`TowerViewModel.kt:212`).
- **Inputs / data:** the floor (`Int`); `GameDataRepository.enemies`; tier tables are in code, not JSON.
- **State & side effects:** none. (Callers keep `towerCurrentFloor`, `towerBestFloor`, milestones in `PlayerFlags`.)
- **Callers:** `QueuedSessionStarter.kt:1099,1134,1316-1326` (session start), `TowerViewModel.kt:197-251,350-351`
  (UI and manual start), `CombatSessionBanner.kt:136-138` (live banner; parses the floor from `activityKey` `tower_floor_N`).
- **Platform coupling:** none inside the object; the builders use `Context` for strings.

## Proposal

- **Target:** `if-core`, module `sim::tower` (`sdk/crates/if-core/src/sim/tower.rs`), as the mapping table says
  (`TowerScaling` -> `sim/tower`); new content table `tower` in `if-content` (`schema/combat.rs` or a new `schema/tower.rs`).
- **Replaces:**
  - **Adoption step:** step 1 for the pure plan; the call sites that build session inputs move at step 3. Needs first:
    `if-content` with the new `tower.json` table and `EnemyData`; `if-ffi` record for the floor plan. The SDK embeds the
    content copy, so it works before step 2 (Android keeps its own `enemies.json` until then; the plan returns enemy
    **keys and scaled enemy records**, which Android can use as a replacement of its own `scaledEnemies`).
  - **Removed from Android:** the body of `TowerScaling.kt:12-64` (tier table, formulas, map copy); the two floor-dungeon
    builders keep only the localised strings (`QueuedSessionStarter.kt:1316-1323`, `TowerViewModel.kt:237-244`) and take
    spawns, level and encounter rate from the plan; `scaledTowerEnemies` (`QueuedSessionStarter.kt:1325-1326`) and
    `TowerViewModel.scaledEnemies` (`:246-247`) are deleted. `object TowerScaling` remains as a wrapper while
    `CombatSessionBanner.kt:138` still calls it. The tier table moves to SDK content `sdk/content/tower.json` (new file; there
    is no Android asset to move).
  - **Stays in Android:** floor and milestone bookkeeping in `PlayerFlags` and `TowerViewModel`, the localised floor names
    (`R.string.tower_floor_label`, `tower_floor_desc`), the banner composable, queue handling.
  - **Kotlin-facing surface:**

```kotlin
// Generated by UniFFI (package uniffi.if_ffi)
data class TowerFloorPlan(
    val floor: Int,
    val recommendedLevel: Int,                 // min(floor * per_floor, cap)
    val encounterRate: Double,                 // 0.65
    val enemySpawns: List<EnemySpawn>,         // tier of the floor (weights unchanged by scaling)
    val enemies: List<KeyedEnemy>,             // the tier's enemies, already scaled (one record per spawn, not the whole table)
    val hpScalingMult: Float,
    val statScalingMult: Float,
    val enemyStrengthPct: Int,                 // ((hpScalingMult - 1f) * 100).roundToInt()
)
class ContentHandle {
    fun towerFloor(floor: Int): TowerFloorPlan // floor <= 0 is treated as floor 1
}

// app wrapper, package com.fantasyidler.simulator (call sites unchanged)
object TowerScaling {
    fun tierFor(floor: Int): List<EnemySpawn> = handle.towerFloor(floor).enemySpawns
    fun hpScalingMult(floor: Int): Float = handle.towerFloor(floor).hpScalingMult
    fun scaledEnemies(floor: Int, enemies: Map<String, EnemyData>): Map<String, EnemyData> {
        val plan = handle.towerFloor(floor)
        return if (plan.hpScalingMult == 1f && plan.statScalingMult == 1f) enemies
               else enemies + plan.enemies.associate { it.key to it.value }
    }
}
```

  - **Call-site changes:** `QueuedSessionStarter.kt:1099,1134` and `TowerViewModel.kt:350-351` read `towerFloor(floor)` once and use
    `enemySpawns`, `recommendedLevel`, `enemies`; `TowerViewModel.kt:212` reads `enemyStrengthPct` instead of recomputing;
    `CombatSessionBanner.kt:138` keeps `TowerScaling.scaledEnemies` (the wrapper overlays the three scaled enemies, no whole-map
    copy on the Kotlin side either). `FLOOR_TIERS` has no reader outside `TowerScaling.kt` (verified by search), so removing it
    breaks nothing.
  - **Behaviour change for players:** none for floors >= 1: same enemies, weights, HP and stats. Floor 0 and below: Android
    gives the 101+ tier, the SDK gives the first tier (Deviation 3); not reachable in play.
  - **Data migration:** none. `tower_current_floor`, `tower_best_floor` and queued `tower_floor_N` activity keys
    (`QueuedSessionStarter.kt:1316`, `CombatSessionBanner.kt:137`) keep their form; the SDK parses the same key
    (`tower_floor_` prefix) when it takes over sessions. `import_android_export` needs no tower-specific work.
- **Shape:**

```rust
// if-content: new single-object table `tower.json` (`Table::Single`), Tower-SPECIFIC (decided 2026-12-06: not a general
// "endless dungeon" table; a second endless mode would get its own table). Schema deliberately close to the Kotlin
// constants. Floor tiers and the scaling parameters (start floor 100, cap floor 250, HP extra 9.0, stat extra 0.3)
// live here, not in code.
pub struct TowerData {
    pub encounter_rate: f64,                        // 0.65
    pub recommended_level: TowerLevelRule,          // { per_floor: 2, cap: 200 }
    pub tiers: Vec<TowerTier>,                      // ascending from_floor, first = 1
    pub scaling: TowerScalingData,
}
pub struct TowerLevelRule { pub per_floor: u32, pub cap: u32 }
pub struct TowerTier { pub from_floor: u32, pub enemy_spawns: Vec<EnemySpawn> }   // tier = last with from_floor <= floor
pub struct TowerScalingData {
    pub start_floor: u32,                           // 100: no scaling up to and including this floor
    pub end_floor: u32,                             // 250: full scaling from here on
    pub hp_extra: f32,                              // 9.0: hp_mult = 1 + progress * hp_extra (stored as the extra, not x10,
    pub stat_extra: f32,                            // 0.3: so the f32 operation order of Android is reproduced exactly)
}

// if-core/src/sim/tower.rs
pub struct TowerFloor<'c> {
    pub floor: u32,
    pub spawns: &'c [EnemySpawn],
    pub recommended_level: u32,
    pub encounter_rate: f64,
    pub hp_mult: f32,
    pub stat_mult: f32,
}
pub fn floor_plan<'c>(tower: &'c TowerData, floor: u32) -> TowerFloor<'c>;
pub fn scaling_progress(tower: &TowerData, floor: u32) -> f32;       // 0 up to start_floor, (clamp(floor,start+1,end)-start)/(end-start)
pub fn hp_scaling_mult(tower: &TowerData, floor: u32) -> f32;
pub fn stat_scaling_mult(tower: &TowerData, floor: u32) -> f32;
/// Scales ONE enemy (decided: enemies are scaled one at a time; there is no whole-table function); `hp` is at least 1,
/// bonuses and defences truncate toward zero. Levels are unchanged. The caller scales only the spawns of the plan.
pub fn scale_enemy(plan: &TowerFloor<'_>, enemy: &EnemyData) -> EnemyData;
/// `((hp_mult - 1.0) * 100.0).round() as i32`: Rust `f32::round` (half away from zero). The value is never negative, so
/// it equals Kotlin `roundToInt()` for every input; the `round_half_up` helper was dropped (decision 4).
pub fn enemy_strength_pct(plan: &TowerFloor<'_>) -> i32;
```

Floor 0 is clamped to floor 1 inside `floor_plan` (decided); the FFI takes Kotlin `Int`, maps `<= 0` to 1 and saturates
above `u32::MAX` (decision 3).

- **Engine integration:** `Command::StartTower { floor }` and the queue entry for a tower session call `floor_plan` and
  `scale_enemy` for the enemies in `plan.spawns`, then hand the result to `sim::combat` (the dungeon simulator takes
  `DungeonSpec { spawns, encounter_rate, recommended_level }` and an enemy lookup). `sessions` stores only the floor in the
  activity (`tower_floor_N`), so a restored session rebuilds the identical plan from content. Views: `TowerView { current_floor,
  next_floor, enemy_strength_pct, ... }` replaces `TowerViewModel.kt:212`; the combat banner view asks the engine for the
  scaled enemy of the running session instead of re-scaling (the live-banner consistency requirement of issue #1494 is then
  structural: there is one scaling call). State touched elsewhere: `tower_current_floor`, `tower_best_floor`, milestones.
- **Content:** new file `tower.json`; example sketch (values from `TowerScaling.kt:14-21,28-33`, `QueuedSessionStarter.kt:1320-1321`):
  `{"encounter_rate": 0.65, "recommended_level": {"per_floor": 2, "cap": 200}, "tiers": [{"from_floor": 1, "enemy_spawns":
  [{"enemy": "goblin", "weight": 40}, ...]}, {"from_floor": 21, ...}, ...{"from_floor": 101, ...}], "scaling":
  {"start_floor": 100, "end_floor": 250, "hp_extra": 9.0, "stat_extra": 0.3}}`. Validator rules (V22 tower, implemented in `if-content`; the first draft said V17, which the requirement rules took):
  first tier starts at floor 1, `from_floor` strictly increasing, every spawn enemy exists in `enemies.json`, `weight >= 1`,
  `start_floor < end_floor`, `hp_extra >= 0`, and the 17 distinct spawn enemies are the ones Android hard-codes
  (all present in `enemies.json`: checked for `goblin`, `abyssal_lord`, `eternal_sentinel`, `void_archon`; the rest
  unverified). Layers/mods may replace the whole file (single-object tables replace whole).
- **Determinism & time:** no RNG, no clock. `f32` arithmetic in the Kotlin order: `progress = (clamp(floor) - start) as f32 / (end -
  start) as f32`; `hp_mult = 1.0 + progress * hp_extra`; `(hp as f32 * hp_mult) as u32` truncates and saturates like
  Kotlin `Float.toInt()`; `.max(1)`; bonuses `(x as f32 * stat_mult) as i32`. Tie behaviour of `1.0f + 0.3f` etc. is exactly
  that of the Kotlin `Float` (IEEE-754 round to nearest even), so results match bit for bit.
- **Text:** the floor name and description (`tower_floor_label`, `tower_floor_desc`, `R.string` keys at
  `QueuedSessionStarter.kt:1318-1319`) stay as text keys with a `floor` argument; the plan carries only the floor number,
  not strings.
- **Persistence:** none new. The activity key `tower_floor_<N>` in queued/active sessions stays as it is.
- **Deviations:**
  1. **Tier table in content (`tower.json`)** instead of code (requested). Reason: balance data, moddable, validated
     against `enemies.json`. Cost: a new content file with no Android asset; Android's wrapper gets tiers from the SDK.
  2. **Scaling per enemy, no whole-map copy** (requested). Reason: `scaledEnemies` copies the entire enemy table (hundreds
     of entries) on every call and per banner `remember`; the SDK scales the three spawn enemies. The set of enemies that
     fight is identical, because only tier enemies spawn on a tower floor.
  3. **`floor == 0` (and negative via FFI) is treated as floor 1**, not as the 101+ tier. Reason: the Android result is an
     accident of `firstOrNull ?: last()`; `towerCurrentFloor = 0` ("not started") is only used for the strength label,
     which is 0% in both.
  4. **Scaling constants stored as the added part** (`hp_extra = 9.0`, `stat_extra = 0.3`) rather than the end multipliers
     10.0 and 1.3, to keep the `Float` operation order and results identical.
  5. **Floor-dungeon level and encounter rate** (`recommendedLevel`, `0.65`) come from the plan instead of being
     duplicated in two Kotlin classes (`QueuedSessionStarter.kt:1316-1323`, `TowerViewModel.kt:237-244`).
  6. **Floor type `u32`** and a `u32` HP in the scaled enemy (content `hp` is `u32`); the FFI converts from Kotlin `Int`
     and saturates (decision 3).
  7. **Rust rounding for the strength label** (decision 4). `enemy_strength_pct` uses `f32::round` instead of Kotlin
     `roundToInt()`; the two differ only on negative ties, and the value is never negative, so this is an accepted,
     irrelevant deviation with no player-visible effect.
  8. **Tower-specific table, not a general endless-dungeon table** (decided). Cost: a future second endless mode adds a
     second table and a second plan function instead of reusing this one.
- **Alternatives:**
  - Faithful port: keep the tier table as a Rust `const` and `scaled_enemies` returning a map; exact Android, but code
    contains content and the map copy stays. Rejected as the default.
  - Generate floors procedurally (a tier per N floors with parameterised enemy lists) in content; flexible for endless
    towers, but changes rules (the 101+ tier is a fixed trio today).
  - A general "endless dungeon" table (several towers by key): **rejected** (decided); `tower.json` stays Tower-specific.
  - Let `end_floor` be open-ended: **rejected** (decided); the cap floor 250 stays in content.
  - Closed-form HP at any floor (`hp * f(floor)`) with no clamp at 250 for an endless tower: out of scope, a rules change.
  - Cache the plan per floor: the plan is O(1) with three enemies; no cache needed.
  - A validator warning that compares the maximum scaled HP with the raid boss `void_sovereign` (the KDoc says 10x HP lands
    "near void_sovereign"): **rejected** (decided 2026-12-06). It is a balance comment, not a rule; a check would turn
    content edits to either side into warnings with no gameplay meaning.
- **Parity tests:** (enemy base values from `enemies.json`: `void_archon` hp 320, `eternal_sentinel` hp 400, `abyssal_lord`
  hp 350, `goblin` hp 20)
  - Tier lookup: floors `1, 20 -> goblin/skeleton/zombie (40/30/30)`; `21 -> orc_warrior`; `40 -> orc_warrior`; `41 -> cave_troll`;
    `60`, `61 -> forge_demon`; `80`, `81 -> void_stalker`; `100 -> abyssal_lord tier` (`void_stalker 35, void_guardian 35,
    abyssal_lord 30`); `101`, `250`, `10_000`, `u32::MAX -> void_archon 35, eternal_sentinel 35, abyssal_lord 30`;
    floor `0 -> same as floor 1` (Deviation 3).
  - Multipliers: `hp_scaling_mult(1) = hp_scaling_mult(100) = 1.0`; `(175) = 5.5` (progress `75/150 = 0.5`); `(250) = (1000) = 10.0`;
    `stat_scaling_mult(250)` and `(175)` equal the Kotlin `Float` values (record from Kotlin: `1f + progress * 0.3f`).
  - Scaled enemies: floor 100 -> every enemy equals its content value; floor 175 -> `void_archon` hp `320 * 5.5 = 1760`;
    floor 250 -> `void_archon` hp `3200`, `eternal_sentinel` `4000`, `abyssal_lord` `3500`; floor 101 -> `void_archon` hp `339`
    (`320 * (1 + 9/150) = 339.2`, truncated); `attack_level` unchanged at every floor.
  - Hand-derived, **unverified until run in Kotlin**: `void_archon` at floor 175 -> `attack_bonus 138`, `strength_bonus 92`,
    `attack_defense 92`, `strength_defense 80`, `ranged_defense 115`, `magic_defense 115` (stat multiplier 1.1499999762 as
    `Float`, truncated after the `Float` product).
  - `enemy_strength_pct`: floor 100 -> `0`; 175 -> `450`; 250 -> `900`; floor 0 (UI) -> `0`.
  - `hp.max(1)`: an enemy with `hp = 0` in a mod scales to 1 at floor 250.
  - Floor dungeon: floor 1 -> `recommended_level 2`; 100 -> `200`; 101 and 250 -> `200`; `encounter_rate 0.65`.
  - Sweep: for floors `1..=300` and each of the 17 tier enemies, compare every scaled field with a Kotlin dump of
    `TowerScaling.scaledEnemies` (about 5,100 records); enemies not in the floor's tier must equal content, which the
    Kotlin wrapper test checks by `scaledEnemies(floor, all)[other] == all[other]`.
  - Decided 2026-12-06: `scale_enemy` is applied per enemy (a test scales the three spawns of floor 250 and asserts that no
    other enemy is touched because none is passed); `floor_plan(0) == floor_plan(1)` and the FFI maps `-3` and `0` to
    floor 1; `enemy_strength_pct` for floors `1..=300` equals the Kotlin `roundToInt` value (all inputs non-negative, so
    `f32::round` agrees); `tower.json` carries `start_floor 100`, `end_floor 250`, `hp_extra 9.0`, `stat_extra 0.3`.
  - Android: no test exists for `TowerScaling`; the Kotlin dump above plus one session-level check
    (`CombatSessionBanner` kill estimate does not sawtooth on floor 175, issue #1494) are the parity evidence.

## Open questions

- **Deferred, explicitly open: where the dungeon spec is assembled.** `recommended_level` and `encounter_rate` are returned
  here; the dungeon simulator proposal decides the `DungeonSpec` shape. Align names when that proposal exists.
- **Content copy (resolved 2026-12-06).** `content/tower.json` is written and the validator confirms that all 17 tier
  enemy keys exist in `enemies.json`; the shipped tiers also weigh to 100 each (a test, not a rule).
- **Documents outside `proposals/` that should change:** `docs/proposals/core/content-types.md` (add `tower.json` to the
  content table and validator rule V22); `docs/design/content-and-text.md` (the `tower` table, single-object, replaceable
  as a whole by layers); `docs/domains/combat/rules.md` (tower rules once implemented); `docs/design/bindings.md`
  (saturating conversion of floor numbers).

## Decision log

- `2026-12-06` — open: proposal written against Android `acb5e30`. Hand-derived stat values are flagged above; nothing was
  run.
- `2026-12-06` — adapted: authors answered the open questions. (3) Unsigned core types (`u32` floor), saturating FFI.
  (4) `round_half_up` dropped; `enemy_strength_pct` uses Rust `round`, documented as an accepted, irrelevant deviation
  (never negative). (10) Floor tiers and scaling parameters (start floor 100, cap floor 250, HP extra 9.0, stat extra 0.3)
  move into a Tower-specific `tower.json`, not a general endless-dungeon table; enemies are scaled one at a time; floor 0
  is treated as floor 1 (recorded as Deviation 3). Still open: the `DungeonSpec` shape, the raid-boss validator warning and
  the check of the 17 tier enemy keys.
- `2026-12-06` — adapted (decision value unchanged): authors answered the remaining questions. (9) The raid-boss validator
  warning tying the 10x HP scaling to `void_sovereign` is **rejected** (balance comment, not a rule; see Alternatives) and
  its open question is removed. (10) The `DungeonSpec` shape stays deferred to the dungeon simulator proposal; the check of
  the 17 tier enemy keys is a validator check on the first run, not a decision.
- `2026-12-06` — implemented in `if-content` (not yet in `if-core`): the `tower` table, `content/tower.json` and validator rule V22. The 17 tier enemy keys all resolve. The scaling functions (`floor_plan`, `scale_enemy`) are still to be written, so the decision stays `adapted`.
- `2026-12-06` — implemented `if-core::sim::tower`: `floor_plan` (floor 0 is floor 1; tier = last with `from_floor <= floor`), `scaling_progress`, `hp_scaling_mult`, `stat_scaling_mult` (`f32`, Kotlin's order), `scale_enemy` (per enemy, returns a `Cow` so an unscaled enemy is not copied; hp at least 1, bonuses and defences truncate, levels untouched) and `enemy_strength_pct`. Tests read the shipped `tower.json`; the hand-derived `void_archon` values at floor 175 (138, 92, 92, 80, 115, 115) hold. Still to do for parity evidence: the Kotlin dump sweep.
