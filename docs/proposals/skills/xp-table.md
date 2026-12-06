# Proposal: XpTable (level 1-99 XP curve)

- **Decision:** adapted (2026-12-06, see Decision log)
- **Fidelity:** faithful
- **Reference:** IdleFantasy-android @ `acb5e30`

## Origin

- **Source:** `app/src/main/kotlin/com/fantasyidler/simulator/XpTable.kt:17-71`; tests
  `app/src/test/kotlin/com/fantasyidler/simulator/XpTableTest.kt:13-80`; frozen data (not loaded by Android)
  `app/src/main/assets/data/xp_table.json`, copied to the SDK as `fixtures/android/xp_table.json`.
- **Kind:** function (pure `object` with a computed constant table).
- **Purpose:** converts the XP a skill has into its level (1-99) and back, and gives the numbers the UI needs for
  progress bars ("XP to next level", "progress through this level"). Every skill, the heirloom items and prestige use it.
- **Behaviour:**
  1. `xpRequirements: LongArray(100)` is built once at class load (`XpTable.kt:23-33`). Index 0 is unused; index `n`
     (1..99) is the total XP needed to *be at* level `n`. With a `Double` accumulator:
     `acc = 0.0; for k in 1..98 { acc += floor(k + 300.0 * 2.0.pow(k / 7.0)); table[k + 1] = (acc / 4).toLong() }`,
     i.e. `XP(n) = floor(1/4 * sum_{k=1}^{n-1} floor(k + 300 * 2^(k/7)))`. `table[1]` stays 0. `toLong()` truncates.
  2. `xpForLevel(level)` clamps the level into 1..99 (`coerceIn`) and returns `table[level]` (`:38-39`).
  3. `levelForXp(xp)` is a linear scan: starts at 1 and increments while `level < 99 && xp >= table[level + 1]`
     (`:42-46`). A negative `xp` returns 1; any `xp >= 13_034_431` (including `Long.MAX_VALUE`) returns 99. XP is not
     capped by the table; banked XP above level 99 is legal (see `PrestigePoints.kt:6-7`).
  4. `xpToNextLevel(xp)` = `table[level + 1] - xp`, 0 at level 99 (`:49-52`). `nextLevelThreshold(xp)` = `table[level + 1]`,
     or `table[99]` at level 99 (`:55-58`).
  5. `progressFraction(xp)` returns `Float`: 1.0 at level 99, otherwise
     `((xp - start).toFloat() / (end - start)).coerceIn(0f, 1f)` where `start = table[level]`, `end = table[level + 1]`
     (`:64-70`). The `Long` divisor is converted to `Float` (Kotlin `Float / Long`), so the division is in `f32`.
  6. Documented anchors (`XpTable.kt:11-15`, `XpTableTest.kt:17-20`): level 1 = 0, 2 = 83, 50 = 101,333,
     99 = 13,034,431. The SDK fixture lists all 99 values (level 98 = 11,805,606).
- **Inputs / data:** none (the formula is in code). `xp_table.json` exists in the assets but nothing reads it
  (`docs/proposals/core/content-types.md`, Behaviour 7).
- **State & side effects:** none. Pure.
- **Callers:** ~90 call sites in 24 files. Rules code: `PlayerRepository.kt:136,281,284,386,428,451,466,493,496,1230,1239,1811`
  (level after every XP grant), `SkillSimulator.kt:70,76,141,147,198,204,267,274,345,352` (level-up detection per
  frame), `MercantileSimulator.kt:29,30,38,41`, `HeirloomStats.kt:25,27`, `PrestigePoints.kt:16`,
  `PrestigeViewModel.kt:180`, plus `QueuedSessionStarter` (7), `WorkerQueuedSessionStarter` (9), `SkillsViewModel` (11,
  including the re-exports `SkillsViewModel.kt:1651,1654`), `PetBattle` (2), `ThievingSimulator` (2),
  `SkillingDungeonSimulator` (2). UI only: `HomeCards.kt:262-265,383-386,772-775`, `LampSkillDialog.kt:201-205`,
  `FarmingScreen`, `AgilitySheet`, `GatheringSheets`, `RunecraftingSheet`, `PetArenaDialogs`.
- **Platform coupling:** none (`kotlin.math` only).

## Proposal

- **Target:** `if-core`, module `skills::xp` (`sdk/crates/if-core/src/skills/xp.rs`). The Android-to-Rust table puts
  `XpTable` into `skills/` (`docs/sdk/crate-layout.md`, mapping table). No dependency on `if-content`.
- **Replaces:**
  - **Adoption step:** step 1 (pure functions and simulators, `docs/sdk/bindings.md`). Needs in the SDK first:
    `if-core::skills::xp` and the `if-ffi` free functions below. No state migration, no content step needed.
    Note that once `SkillSimulator` and `PlayerRepository.addXp*` move behind the SDK (steps 1/3), most of the 90 calls
    become internal Rust calls; the Kotlin wrapper then serves only the Compose screens.
  - **Removed from Android:** the body of `XpTable.kt:17-71` (formula, `buildTable`, scan loop, `xpRequirements`
    array) is deleted. `object XpTable` stays as a thin wrapper (five one-line delegates) with the identical public API
    so the 90 call sites do not change (see Call-site changes). `XpTableTest.kt` stays and runs against the wrapper.
    `app/src/main/assets/data/xp_table.json` is not shipped to the SDK content (it is unused); it exists in the SDK only as the
    fixture `fixtures/android/xp_table.json`.
  - **Stays in Android:** the `SkillsViewModel.kt:1651,1654` re-export helpers and all progress-bar composables; the
    int `Level` display formatting. Nothing platform-specific is in the unit itself.
  - **Kotlin-facing surface:** (decided 2026-12-06, revised the same day: copy Android) **all five** Android functions are
    `if-ffi` exports (UniFFI `#[uniffi::export]`, package `uniffi.if_ffi`): `xp_for_level`, `level_for_xp`,
    `xp_to_next_level`, `next_level_threshold`, `progress_fraction`, all derived from the one table inside Rust, plus
    `xp_table()` as an extra export (one crossing for the whole curve, for lists). The core types are unsigned (`u64` XP,
    `Level(u8)`); the FFI converts to Kotlin `Int`/`Long` at the boundary and **saturates** (a negative Kotlin XP becomes
    0, a level outside 1..=99 is clamped, a `u64` above `Long.MAX_VALUE` becomes `Long.MAX_VALUE`).

```kotlin
// Generated by UniFFI (package uniffi.if_ffi); the app wrapper keeps the old object.
fun xpForLevel(level: Int): Long                 // clamps to 1..99, like coerceIn
fun levelForXp(xp: Long): Int                    // negative xp -> 1; >= 13_034_431 -> 99
fun xpToNextLevel(xp: Long): Long                // 0 at level 99
fun nextLevelThreshold(xp: Long): Long           // table[99] at level 99
fun progressFraction(xp: Long): Float            // 1.0 at level 99, f32 arithmetic as Android
fun xpTable(): List<Long>                        // extra: 99 entries, index 0 = level 1, one crossing for the whole curve

// app wrapper, package com.fantasyidler.simulator (unchanged public API; every function is a one-line delegate)
object XpTable {
    fun xpForLevel(level: Int): Long = uniffi.if_ffi.xpForLevel(level)
    fun levelForXp(xp: Long): Int = uniffi.if_ffi.levelForXp(xp)
    fun xpToNextLevel(currentXp: Long): Long = uniffi.if_ffi.xpToNextLevel(currentXp)
    fun nextLevelThreshold(currentXp: Long): Long = uniffi.if_ffi.nextLevelThreshold(currentXp)
    fun progressFraction(currentXp: Long): Float = uniffi.if_ffi.progressFraction(currentXp)
    // Optional, for Compose lists that read many levels per frame: val table by lazy { uniffi.if_ffi.xpTable() }
}
```

  - **Call-site changes:** none in step 1: every caller listed under Callers keeps calling `XpTable.*`. The only
    removed member is the public `xpRequirements` array; it is read nowhere outside `XpTable.kt` (verified by
    search), so nothing breaks. No arithmetic remains in Kotlin: all five functions delegate. Screens that read many
    levels per frame (`HomeCards.kt`) may cache `xpTable()` once to avoid a JNI crossing per call (optional, the
    results are the same).
  - **Behaviour change for players:** none. Same table, same thresholds, same `f32` progress arithmetic.
  - **Data migration:** none. XP is stored as `Long` in `Player.skillXp` (JSON in Room) and stays a number.
    `import_android_export` is unaffected (it carries XP values, never levels derived here). A stored negative XP
    (not producible by the game) would be read as 0 by the SDK.
- **Shape:**

```rust
// if-core/src/lib.rs  (crate root: the ONE place where the level cap is written)
pub const MAX_LEVEL: u8 = 99;
// Everything else is derived in const context with `as` casts and never repeats the literal 99:
//   XP table length (below), the prestige threshold level (`Level::MAX`), the heirloom item-level cap,
//   the last Mercantile tier (`economy::mercantile`; the other tiers stay literal).

// if-core/src/skills/xp.rs
const TABLE_LEN: usize = MAX_LEVEL as usize;

/// A skill level, always in 1..=MAX_LEVEL.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Level(u8);
impl Level {
    pub const MIN: Level = Level(1);
    pub const MAX: Level = Level(MAX_LEVEL);
    pub fn new(level: u8) -> Option<Level>;   // None outside 1..=MAX_LEVEL
    pub fn clamped(level: i64) -> Level;      // Kotlin coerceIn(1, 99); the FFI Int lands here
    pub fn get(self) -> u8;
}

/// Total XP: a bare, unsigned u64 (no newtype). The FFI converts to Kotlin Long and saturates.
pub type Xp = u64;

/// Thresholds for levels 1..=MAX_LEVEL (index = level - 1). A committed literal typed `[u64; TABLE_LEN]`: a
/// literal of the wrong length is a compile error. Regenerated by a script, guarded by a CI test (see Determinism).
pub static XP_TABLE: [Xp; TABLE_LEN] = todo!();

pub fn xp_for_level(level: Level) -> Xp;
pub fn level_for_xp(xp: Xp) -> Level;            // binary search (partition_point) over XP_TABLE
pub fn xp_to_next_level(xp: Xp) -> Xp;           // 0 at level 99
pub fn next_level_threshold(xp: Xp) -> Xp;       // XP_TABLE[98] at level 99
pub fn progress_fraction(xp: Xp) -> f32;         // 1.0 at level 99, clamped to 0..=1, f32 arithmetic
```

- **Engine integration:** no command or event of its own. Used by `skills` (apply XP, emit `LevelUp`), by the gathering
  and crafting simulators (`sim/`), by `modifiers::heirloom` (item level), by `prestige` (level-99 test) and by
  views (`SkillView { level, xp, xp_to_next, progress }`). It touches no state.
- **Content:** none; the table is a rule, not content. The fixture `fixtures/android/xp_table.json`
  (`{"description": ..., "levels": {"1": 0, ..., "99": 13034431}}`) is only read by tests.
- **Determinism & time:** no RNG, no clock. The table is a committed `static` literal typed `[u64; TABLE_LEN]`
  (generated from the formula and checked in), not computed at runtime: `2.0.pow(k / 7.0)` goes through the platform
  `libm` (`powf`/`pow`) and can differ by one ulp between targets (Android bionic, glibc, wasm), and a `floor` over a
  value that lands on an integer would then flip. **Regeneration** (decided 2026-12-06): an `#[ignore]`d test in `if-core`
  recomputes the literal from the Android formula and prints it for pasting
  (`cargo test -p if-core -- --ignored print_xp_table`); it is run by hand when the curve is ever changed on purpose. No
  separate tool crate. **CI guard:** a test recomputes the formula in `f64` and requires
  equality with both the literal and `sdk/fixtures/android/xp_table.json`, so the literal can never drift unnoticed;
  changing `MAX_LEVEL` without regenerating fails to compile (array length) before the test even runs.
- **Text:** none.
- **Persistence:** none. XP stays `u64` in the snapshot (`Player.skillXp` values on import).
- **Deviations:**
  1. **`Level` newtype (1..=99) and `u64` XP instead of `Int`/`Long`.** Reason: makes the "level is always valid"
     and "XP is never negative" invariants types instead of `coerceIn` calls. Cost: the FFI wrapper converts
     (`Long` -> `u64` with negatives mapped to 0, `Int` -> `Level::clamped`); observable results are identical,
     because Kotlin also returns level 1 for negative XP and clamps the level.
  2. **Literal table instead of the formula at load.** Reason: platform-independent bits (see Determinism). Values
     identical by test.
  3. **Binary search instead of a linear scan.** Reason: fewer comparisons on the hot path (`levelForXp` runs once per
     simulated frame, `SkillSimulator.kt:70,76`); same result for every input.
  4. **`xpRequirements` is not exposed** (private to the module; `xp_table()` is an extra export that returns a copy for UI
     use, no Android counterpart).
  5. **One global curve, one written cap** (decided). `MAX_LEVEL` lives once in `if-core` and everything else derives
     from it by `as` casts in const context. The per-skill `max_level` of `skills/*.json` is still ignored, as on
     Android. Cost: raising the cap later means regenerating the literal (compile error until done), by design.
  6. **(Removed 2026-12-06.)** The earlier deviation "FFI exports three functions, not five" was revised by the authors:
     the FFI follows Android and exports all five functions, plus `xp_table()` as an extra (see Kotlin-facing surface and
     Decision log). Numbering of the other deviations is kept.
  7. **Unsigned core, saturating FFI** (decided). `u64`/`u8` in Rust; the FFI saturates into Kotlin `Long`/`Int` and
     clamps negatives to 0 on the way in. Same observable results for every value the game can produce.
- **Alternatives:**
  - `LazyLock<[u64; 99]>` filled from the formula on first use: closest to Android and no checked-in literal, but
    needs `std` sync primitives (the crate forbids global state elsewhere), a first-call cost, and keeps the libm
    dependence; **rejected** (literal chosen).
  - Make the curve data (`xp_curve.json` with per-skill curves) so mods can reshape it: more flexible, but the
    curve is a core balance rule and Android has one global curve; **rejected** for now (one global curve decided).
  - A `Xp` newtype with saturating `add`: **rejected**, XP stays a bare `u64` (decided); saturating addition belongs
    to the `skills` command proposal as a free function.
  - Export only `xp_for_level`, `level_for_xp` and `xp_table()` and derive the other three in the Kotlin wrapper:
    **rejected 2026-12-06** (first answer, revised): all five functions are exported as in Android, derived from the one
    table in Rust, so no arithmetic is duplicated in Kotlin.
- **Parity tests:**
  - Anchors (from `XpTableTest.kt:16-21`): `xp_for_level(1) = 0`, `(2) = 83`, `(50) = 101_333`, `(99) = 13_034_431`.
    Additional fixture points: `(3) = 174`, `(10) = 1_154`, `(20) = 4_470`, `(98) = 11_805_606`.
  - All 99 values equal `fixtures/android/xp_table.json` `levels."1".."99"`; the recomputed `f64` formula equals the
    literal; thresholds strictly increase (`XpTableTest.kt:24-31`).
  - `Level::clamped(0) = Level::clamped(-5) = 1`, `Level::clamped(200) = 99` (`XpTableTest.kt:34-38`);
    `Level::new(0) = None`, `Level::new(100) = None`.
  - Inverse property: `level_for_xp(xp_for_level(l)) = l` for l in 1..=99 (`XpTableTest.kt:41-45`).
  - Boundaries: `level_for_xp(0) = 1`, `(82) = 1`, `(83) = 2`, `(101_332) = 49`, `(101_333) = 50`,
    `(13_034_430) = 98`, `(13_034_431) = 99`, `(u64::MAX) = 99`.
  - `xp_to_next_level(0) = 83`; `(11_805_606) = 1_228_825` (start of level 98); `(13_034_431) = 0`; `(u64::MAX) = 0`.
  - `next_level_threshold(0) = 83`; `(13_034_431) = 13_034_431`.
  - `progress_fraction(0) = 0.0`; `(13_034_431) = 1.0`; `(41)` equals `41f32 / 83f32` bit for bit (about 0.494, Android
    asserts 0.5 +- 0.05); stays in `0.0..=1.0` for `0, 50, 1_000, 101_333, 5_000_000, 13_034_431`.
  - Cross-implementation: dump `levelForXp` for 10,000 seeded XP values from Kotlin (`XpTable`) and require equality
    with the SDK.
  - Decided 2026-12-06: `XP_TABLE.len() == MAX_LEVEL as usize` (compile-time via the array type; a test asserts it
    too); the regeneration script reproduces the committed literal byte for byte; FFI saturation: `xpForLevel(-5)`,
    `(0)` -> level 1 value, `(500)` -> level 99 value, `levelForXp(Long.MIN_VALUE) = 1`, `levelForXp(Long.MAX_VALUE) = 99`;
    `xpTable()` has 99 entries and equals the fixture; the five exported functions equal the Rust functions over the same
    sweep (`progressFraction` bit for bit, `xpToNextLevel` and `nextLevelThreshold` agree with `xpTable()` and
    `levelForXp` for every sweep value); the FFI exports exactly these five functions plus `xpTable()` (no wrapper
    arithmetic is left to test); the printed output of `print_xp_table` equals the committed literal byte for byte.
  - Android tests to run unchanged against the wrapper: `XpTableTest` (8 tests); indirectly every test that calls
    `SkillSimulator`, `MercantileSimulator` and `PlayerRepository` XP paths (`PlayerRepository` tests were not
    individually enumerated: unverified).

## Open questions

- **Documents outside `proposals/` that should change:** `docs/process/testing.md` (the `#[ignore]`d `print_xp_table` test,
  its invocation `cargo test -p if-core -- --ignored print_xp_table`, and the CI guard for `XP_TABLE`); `docs/domains/skills/rules.md` (list the curve formula and `MAX_LEVEL` once implemented);
  `docs/proposals/core/content-types.md` (the `max_level` default of `skills/*.json` is documented but not read: say
  so); `docs/design/bindings.md` (FFI saturation rule for unsigned core types, see decision 3); `docs/design/crate-layout.md`
  (`MAX_LEVEL` at the `if-core` crate root).

## Decision log

- `2026-12-06` — open: proposal written against Android `acb5e30` (analysed by reading; the Android tests were not
  executed, anchors checked against `fixtures/android/xp_table.json` by reading).
- `2026-12-06` — adapted: authors answered all open questions. (1) One global curve; `pub const MAX_LEVEL: u8 = 99` in
  `if-core` is the only written cap, everything else derives it with `as` casts (`TABLE_LEN`). (2) `XP_TABLE` is a
  committed literal typed `[u64; TABLE_LEN]`, with a regeneration script and a CI test against the Android formula and
  `fixtures/android/xp_table.json`; XP is a bare `u64`, `Level(u8)` newtype clamped 1..=`MAX_LEVEL`, `level_for_xp` by
  binary search. (3) Core types are unsigned; the FFI converts to Kotlin `Int`/`Long` and saturates, and exports
  `xp_for_level`, `level_for_xp` and a one-call `xp_table()`. Per-skill `max_level`, the `Xp` newtype, the whole-curve
  export and the regeneration workflow questions are closed by these decisions.
- `2026-12-06` — adapted (decision value unchanged; **revises decision 3's FFI part**): authors chose to copy Android. The
  FFI keeps all five XP functions as exports (`xp_for_level`, `level_for_xp`, `xp_to_next_level`, `next_level_threshold`,
  `progress_fraction`), derived from the one table as in Android, plus `xp_table()` as an extra export; the Kotlin wrapper
  holds no arithmetic any more and the "only three exports" deviation is removed. The table generator is an `#[ignore]`d
  test in `if-core` (`cargo test -p if-core -- --ignored print_xp_table`), not a new tool crate; its open question is
  closed.
- `2026-12-06` — code exists (commit `5a479b6`): `if-core/src/skills/xp.rs` (`MAX_LEVEL`, `xp_table`, `xp_for_level`,
  `level_for_xp`, `xp_to_next_level`, `next_level_threshold`, `progress_fraction`, the `#[ignore]`d `print_xp_table` and
  the generated `xp_table.rs`). The decision stays `adapted` (not `implemented`: no `docs/domains/skills/rules.md` yet).
  The `if-ffi` exports are not part of that commit (unverified).
