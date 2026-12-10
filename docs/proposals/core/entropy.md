# Proposal: Chances, entropy and chaos intervention

- **Decision:** accepted (2026-12-08, see Decision log)
- **Fidelity:** reinterpreted (the rolls of Android are kept as plain yes/no rolls, ranges and weighted picks, but every chance becomes
  an integer on a per-save scale, all rolls go through one seeded `Rng` helper layer, and entropy plus chaos intervention are SDK
  originals with no Android counterpart)
- **Reference:** IdleFantasy-android @ `acb5e303`
- **Owns:** chances (`Chance`, `ChanceScale`), entropy, chaos intervention, weighted tables, the `Rolls` helpers, stream forking and the
  master seed. The active set and effects are [`core/spheres-and-effects`](spheres-and-effects.md); game time and offline settlement are
  [`core/game-clock`](game-clock.md). Those are linked, not restated here.
- **Marking:** anything this proposal added beyond the decisions of 2026-12-08 was tagged **proposed addition**; the authors decided
  every one on 2026-12-10 (see *Decided (2026-12-10)*). Luck as a stat of entities is a separate proposal, [`core/luck`](luck.md).

## Origin

- **Source:** the rolls are spread over the whole rules code of Android; there is no single class. The concentrated places:
  - `app/src/main/kotlin/com/fantasyidler/simulator/SkillSimulator.kt:62,133,190,260,334` (one `random: Random = Random.Default`
    parameter per simulator entry point), `:88` (gem drop), `:93,153,218,288,355` (pet drop), `:210-216` (fishing drop table),
    `:270,281` (gathering xp range and drops), `:347` (agility laps)
  - `app/src/main/kotlin/com/fantasyidler/simulator/CombatSimulator.kt:56,435` (`random` parameter), `:81-83` (spawn pool), `:122,247`
    (spawn pick), `:202-220,259` (hit rolls and damage ranges), `:235-240` (drop table), `:338` (rare drop), `:743-745` (boss rare and pet)
  - `app/src/main/kotlin/com/fantasyidler/simulator/ThievingSimulator.kt:57,69,93-106`,
    `SkillingDungeonSimulator.kt:28,39,49,54`, `MercantileSimulator.kt:24,32,39,45`
  - `app/src/main/kotlin/com/fantasyidler/simulator/PetBattle.kt:304-315` (target, special, hit, crit), `:367-395,419-420` (encounter
    team and drops), `:486,511,533-538,548-552` (boss and ultimate), `:560-567` (replay seeds)
  - `app/src/main/kotlin/com/fantasyidler/repository/PlayerRepository.kt:88-93` (`sigilScaledQty`), `:553-555` (treasure coins and gem)
  - `app/src/main/kotlin/com/fantasyidler/repository/QueuedSessionStarter.kt:744,1265,1285` (pet drop over 60 minute-frames),
    `:1249-1253` (`petDropChance`), `FarmingRepository.kt:164,186,200`, `SlayerRepository.kt:65-66,141-142`,
    `MonumentRepository.kt:115,141`, `DailyQuestRepository.kt:214-217`, `WeeklyQuestRepository.kt:243,256`
  - `app/src/main/kotlin/com/fantasyidler/ui/viewmodel/CraftingViewModel.kt:915,926` and `SkillsViewModel.kt:1638` (secondary material
    save chance, `Random.nextFloat() >= saveChance`)
  - Content fields: `app/src/main/kotlin/com/fantasyidler/data/json/DungeonData.kt:12` (`encounter_rate`, `:35` `weight`),
    `SkillingDungeonData.kt:20` (`note_chance_per_frame`), `TownRepository.kt:131-143,169-181` (building chances)
- **Kind:** repository logic and simulator logic (cross-cutting); JSON content (chance and weight fields).
- **Purpose:** every random outcome of the game: drops, pet drops, hits and misses, thieving success, spawn picks, quest and shop
  generation, material preservation.
- **Behaviour (rolls):**
  - **Yes/no chance.** `random.nextDouble() < chance` with strict `<`: `SkillSimulator.kt:88,93,213,281`,
    `CombatSimulator.kt:235,338,743`, `ThievingSimulator.kt:69,98`, `SkillingDungeonSimulator.kt:49,54`. A chance of 0.0 never succeeds
    and 1.0 always does (the double is in `[0, 1)`); `SkillSimulatorRngTest` pins both. Derived chances are computed as doubles first:
    the gem chance is `(gemData.dropRate * gemChanceMult).coerceAtMost(1.0)` (`SkillSimulator.kt:88`), the pet chance is the literal
    `1.0 / 1000.0` when a pet boosts the skill (`QueuedSessionStarter.kt:1252-1253`), hit chances come from accuracy formulas
    (`CombatSimulator.kt:202`).
  - **Fixed literals in code.** Several chances are not content: the fishing drop-table gate `nextDouble() > 0.8`
    (`SkillSimulator.kt:210`), the farming pet `1.0 / 1000.0` and magic bean `nextInt(100) == 0` (`FarmingRepository.kt:186,200`), the
    monument `nextInt(4) == 0` and jackpot `TOUCH_JACKPOT_ONE_IN` (`MonumentRepository.kt:115,141`), the pet battle `CRIT_CHANCE`,
    `SPECIAL_CHANCE`, `ALPHA_CHANCE` (`PetBattle.kt:306,314,387`), the treasure gem `TREASURE_GEM_CHANCE`
    (`PlayerRepository.kt:554`), the crafting pet `1.0 / 1000.0` (`CraftingViewModel.kt:585`) and the pity denominators of the dwarven
    and divine drops (`DailyQuestRepository.kt:214`, `WeeklyQuestRepository.kt:243`). Their values are `unverified` here.
  - **Per-frame repeats.** The pet drop of a crafting or runecrafting session is `(0 until 60).any { nextDouble() < p }`
    (`QueuedSessionStarter.kt:744,1285`), that is 60 independent trials folded into one result.
  - **Ranges.** `nextInt(min, max + 1)`: damage `0..maxHit` (`CombatSimulator.kt:202,214`), quantities and xp (`:237`,
    `SkillSimulator.kt:270`), coins (`ThievingSimulator.kt:93`, `MercantileSimulator.kt:32`). Inclusive on both ends.
  - **Rounding roll.** `sigilScaledQty` rolls the fractional part of `qty * mult` as the chance of one extra item
    (`PlayerRepository.kt:88-93`); the SDK port is `crates/if-core/src/economy/sigil.rs:13`.
  - **Weighted picks.** The only weight-driven resolution found is the enemy spawn: `dungeon.enemySpawns.flatMap { List(spawn.weight)
    { spawn.enemy } }` builds a pool with `weight` copies per enemy, and a pick is `spawnPool[rnd.nextInt(spawnPool.size)]`
    (`CombatSimulator.kt:81-83,122,247`; the content field is `DungeonData.kt:35`). A fresh type is picked after every kill
    (`:129-131`, issue #1557). `totalWeight` is also used by the safety estimate (`:837-850`). Uniform picks over a list exist
    (`alive[rnd.nextInt(alive.size)]`, `PetBattle.kt:304,511`; `.random()` at `SlayerRepository.kt:65`, `PlayerRepository.kt:555`,
    `MonumentRepository.kt:141`); they are equal-weight picks.
  - **Independent drop lists, not weighted tables.** Enemy, thieving, gathering and skilling-dungeon drop tables roll **each entry
    on its own** (`CombatSimulator.kt:234-240`, `SkillSimulator.kt:212-216`, `ThievingSimulator.kt:97-101`); several entries can drop
    in one kill and none may. They are lists of yes/no chances, not weighted tables.
  - **Unused field.** `encounter_rate` is declared in `DungeonData.kt:12` and set to `0.65` in `QueuedSessionStarter.kt:1321`, but a
    search of `app/src/main/kotlin` found no roll against it (`unverified`: only a grep of `encounterRate`).
  - **Seeding.** Rule simulators are **not seeded**: every entry point defaults to `Random.Default` (`SkillSimulator.kt:62`,
    `CombatSimulator.kt:56`, ..., `CombatViewModel.kt:1280`); only tests pass `Random(seed)` (`SkillSimulatorRngTest.kt:42-104`).
    Three kinds of seeding exist: (1) **pet battles** draw `Random.nextLong()` as a seed, store it and replay the battle from it
    (`PetArenaRepository.kt:203,220-226,289`; `PetBattle.kt:560-567`); (2) **day-seeded generation** uses the calendar day as the seed,
    so every player sees the same result: `DailyQuestRepository.kt:100,114`, `WeeklyQuestRepository.kt:112,126`,
    `GuildRepository.kt:582,716`, `MercenaryRepository.kt:41,46`, `InnViewModel.kt:141,154,164`; (3) everything else uses the global
    `Random`. There is no per-session or per-save seed and no stream forking.
- **Inputs / data:** `app/src/main/assets/data/` (copied into the SDK `content/`): `chance` (1 028 uses per the authors' count; the
  rarest value seen is `0.0002`, `content/enemies.json:4141`; values seen have at most four decimals, `unverified` for every row),
  `encounter_rate` (`tower.json`, `dungeons/*`), `note_chance_per_frame` (`skilling_dungeons/*`), `drop_rate` (`gems.json`),
  `secondary_material_save_chance` and `idle_ticket_bonus_chance` (`buildings.json`), `pet_chance` (`pet_arena.json`), and `weight`
  (126 uses in 38 files, counted in `content/`; the `dungeons/*.json` spawn lists). A search of `content/` for the union of these keys
  found 1 213 occurrences in 58 files.
- **State & side effects:** none beyond the results; the global `Random` has no state the app persists. Pet battle seeds are stored with
  the battle (`PetArenaRepository.kt:203`).
- **Callers:** every simulator entry point, collect (`HomeViewModel`), crafting and skills view models (save chance), quest and guild
  generation, pet arena.
- **Platform coupling:** `kotlin.random.Random` (and `Random.Default`, `Random.nextLong()` as the entropy source). `Random.nextFloat()`
  in `CraftingViewModel.kt:915,926` and `SkillsViewModel.kt:1638` is a float roll, `Float` chances come from `TownRepository.kt:131-181`.

## Proposal

- **Target:** `if-content` (the `Chance` and `ChanceScale` types, the loader conversion, validator rules V56-V59, the `Entropy` and
  `ChaosIntervention` modifier kinds in `schema/modifiers.rs`, the `chaos_intervention` and `exclusive` table fields) and `if-core` (new
  module `rng/` next to the Phase 3 `Rng` port: `rolls.rs` for the chance, range and weighted-table helpers). The `Rng` trait and the
  seeded implementation are Phase 3 (`docs/sdk/todo/phase-3-core-state.md`); this proposal defines what sits on top.
- **Replaces:** every `kotlin.random.Random` use in the rules code listed above, and the per-simulator `random` parameter. Platform
  randomness (a fresh seed for a new save) stays in the client; see *Replaces (adoption)*.
- **Shape:**

```rust
// if-content: chance.rs (new)
/// The whole number that stands for a chance of 1 inside a save. A variable (default 10_000), fixed per save.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ChanceScale(u32);                      // 2..=2^24; validated at ingress (new save, save load)
impl ChanceScale { pub const DEFAULT: Self; pub fn get(self) -> u32; }

/// A probability in units of 1/scale. 0 = never, scale = always. Cannot be built without a scale.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Chance(u32);
impl Chance {
    pub const NEVER: Self;
    pub fn always(scale: ChanceScale) -> Self;
    /// Content and derived values (0.0..=1.0): round to nearest; exactly 0.0 and 1.0 stay exact; a value in (0, 1) never becomes
    /// 0 or `scale` (clamped to 1 or scale - 1). `clamped` reports the clamp so the loader can warn.
    pub fn from_f64(value: f64, scale: ChanceScale) -> Converted;
    pub fn units(self) -> u32;
    pub fn to_f64(self, scale: ChanceScale) -> f64;  // views and serialisation only; never used in a roll
}
pub struct Converted { pub chance: Chance, pub clamped: bool, pub rel_error: f64 }

/// A weighted table. Weights are plain integers (not chances); `exclusive` groups mark mutually exclusive outcomes.
pub struct WeightedTable<T> {
    pub entries: Vec<WeightedEntry<T>>,
    pub chaos_intervention: bool,                  // content: default true
}
pub struct WeightedEntry<T> { pub outcome: T, pub weight: u32, pub exclusive: Option<Key> }

// if-core: rng/rolls.rs (new, on top of the Phase 3 Rng port)
pub struct Entropy(u32);                          // 0..=scale; 0 = the designed chances
pub struct ChaosParams { pub max: Chance, pub max_extra: u32, pub curve: Option<CurveId> }   // variables + curves.json

/// Borrowed view over an Rng stream plus the settings that apply to every roll of a session.
pub struct Rolls<'a, R: Rng> { rng: &'a mut R, scale: ChanceScale, entropy: Entropy, chaos: ChaosParams /* ... */ }
impl<R: Rng> Rolls<'_, R> {
    /// Yes/no: blends `chance` toward 1/2 by entropy, then one integer draw.
    pub fn chance(&mut self, chance: Chance) -> bool;
    /// Inclusive range; unaffected by entropy. Unbiased (rejection sampling), so the result never depends on the platform.
    pub fn range(&mut self, min: i64, max: i64) -> i64;
    /// A weighted pick: blended weights, then the chaos intervention. Returns one or more outcomes in pick order.
    pub fn pick<'t, T>(&mut self, table: &'t WeightedTable<T>) -> Picks<'t, T>;
    /// `whole + one extra with probability frac`: the rounding roll of sigil_scaled_qty. NOT blended (decided 2026-12-10: it is
    /// arithmetic that keeps the expected quantity exact, not a chance).
    pub fn fraction(&mut self, numerator: u64, denominator: u64) -> bool;
    /// Closed form for n independent trials of `chance`: floor(n * p) plus one extra by `fraction`; O(1). Used by the `simulate`
    /// strategy of core/game-clock; the `segmented` strategy rolls nothing.
    pub fn expected_count(&mut self, trials: u64, chance: Chance) -> u64;
}
pub struct Picks<'t, T> { pub first: &'t T, pub extra: Vec<&'t T> /* chaos interventions */ }

// pure, integer only
pub fn blend_chance(p: Chance, e: Entropy, scale: ChanceScale) -> Chance;
pub fn blended_weights(weights: &[u32], e: Entropy, scale: ChanceScale) -> BlendedWeights;   // exact integers, no rounding
pub fn chaos_chance(e: Entropy, chaos: &ChaosParams, modifier: &Resolved, scale: ChanceScale) -> Chance;
```

### Decided design (2026-12-08)

All items were decided by the authors on 2026-12-08 (grilling session, Q65-Q79 in the plan); they are the proposal, not questions.

- **C1 Chance scale.** Every chance is an unsigned integer on `chance_scale`, a variable (default 10 000, meaning 1.0), fixed per save when
  the save is created and stored in it. Content keeps writing chances as floats 0.0-1.0 (already the case); the loader converts them with
  round-to-nearest. A non-zero chance never becomes 0 and a chance below 1.0 never becomes certain (clamped to 1 unit or `scale - 1`,
  with a warning). A validator warning fires when the scale is too coarse for the rarest chance of the loaded content. Multipliers (the
  blessing magnitude 1.05), percent bonuses (`xp_pct`) and weights are not chances and stay as they are. New fields (`fail_chance`, ...)
  use the same 0.0-1.0 format.
- **C2 Seeded rolls.** All rolls go through the seeded `Rng` port (decided; the stream forked per session and `fork(master, domain, counter)` were
  kept on 2026-12-10); the same seed (and the same commands
  and clock input) gives the same game. Integer rolls change individual outcomes against Android's `nextDouble`; that is accepted,
  because simulator parity is statistical (Phase 4).
- **C3 Entropy.** A variable (default 0) plus the modifier kind `Entropy`, clamped to `0..chance_scale`. Entropy 0 is the designed
  chances. It blends every yes/no chance toward a coin flip, `p' = p + (0.5 - p) * e`, and every weighted table toward uniform,
  `w' = w + (mean - w) * e`; at the maximum every yes/no is 50% and every table outcome is equally likely. Ranges (min..max quantities)
  are unaffected. It is implemented once in the `Rolls` helpers; callers never handle entropy. Integer arithmetic only.
- **C4 Chaos intervention.** On every weighted resolution there is a chance that the table yields more than one outcome. The chance is a
  curve of entropy, by default `chaos_intervention_max * e^2` (the curve lives in `curves.json` of `core/modifier-activation`; the max is
  a variable, default 0.5); at entropy 0 it is skipped entirely (no roll, no cost). One intervention adds one extra draw without
  replacement from the same blended table and can chain up to `chaos_intervention_max_extra` (variable, default 1). Authors can switch it
  off per table (`chaos_intervention: false`) and mark choices with an `exclusive` group: an extra draw that lands in a group already
  picked is dropped, not redrawn. Chaos intervention is neutral (good or bad). The modifier kind `ChaosIntervention` adjusts how often it happens, never
  which outcome.

### Behaviour

1. **Conversion at load.** `Chance::from_f64(v, scale)`: `units = round_half_up(v * scale)` computed once per content field (the only
   float use, at load; never in a roll). `v == 0.0` gives `0` and `v == 1.0` gives `scale`. For `0 < v < 1`: a result of 0 becomes 1, a
   result of `scale` becomes `scale - 1`, and `clamped` is set. A value outside `[0, 1]` or non-finite is a content error (V56). The
   relative rounding error `|units / scale - v| / v` is reported; the loader warns above 1% (V57). With the default scale the values seen
   in content (at most four decimals, rarest `0.0002` = 2 units) convert exactly. The conversion is also used for **derived** chances
   (gem `drop_rate * multiplier`, hit chances from stats, `petDropChance`): the modifier stack and formulas stay `f64`, and the result
   becomes a `Chance` at the roll boundary with the same rules.
2. **Blending a chance.** With `S = scale`, `e` the effective entropy and `p` in units, `p' = floor((2*p*(S - e) + S*e + S) / (2*S))`,
   which is `p + (S/2 - p) * e / S` rounded to nearest, in `u64` (the numerator is below `3 * 2^48` for `S <= 2^24`). Checks: `e = 0`
   gives `p` exactly; `e = S` gives `S / 2` for every `p`; `S = 10 000`, `e = 5 000`, `p = 2` (`0.0002`) gives `2 501` (`0.2501`).
   The roll is `rng.below(S) < p'` (a draw in `0..S`, strict `<`, as in Kotlin). A chance of exactly 0 or `S` is **not** blended
   (decided 2026-12-10): "never" and "always" stay exact at any entropy, by rule, without a content marker.
3. **Blending a table.** For `n` entries, weights `w_i`, `sum = Σ w_i`, the blended weight is `W_i = w_i * n * (S - e) + sum * e`, an exact
   integer (no rounding at all); `Σ W_i = n * sum * S`. A pick draws `rng.below(Σ W_i)` (a `u128` helper; `n`, `sum` and `S` bounded by the
   validator so the product fits `u64`) and walks the cumulative sum. `S = 10 000`, `e = 5 000`, weights `[8, 1, 1]` give
   `W = [170 000, 65 000, 65 000]` (0.567, 0.217, 0.217; designed 0.8, 0.1, 0.1). `e = S` gives equal `W_i`. Entries of weight 0 stay at
   0 at every entropy (decided 2026-12-10): they take part in neither the blend nor `n`.
4. **Chaos intervention on a pick.** After the first draw, if the table allows it (`chaos_intervention` is true, the table has at least two
   entries, and `e > 0`): compute `p_li`; roll it (as a plain integer roll, **not** blended, so entropy is not applied twice); on
   success remove the picked entry from the working table (without replacement) and draw one extra from the same blended weights; if the
   extra falls into an `exclusive` group already picked, **drop it** (no redraw); repeat while the interventions taken are below
   `chaos_intervention_max_extra`. `p_li = clamp(modified(curve(e)), 0, S)` where the default curve is `max * e^2 / S^2` in units
   (`max = 5 000`, `e = 5 000` gives `1 250`, 12.5%) and the `ChaosIntervention` modifier (`mul` or `add` over the resolved stack) scales
   it. At `e = 0` the function returns before any roll and before any `Rng` call, even when the modifier is positive.
5. **No per-tick work.** `Entropy` and the chaos chance are resolved from the modifier stack when a session starts (a session uses the
   settings at its start, like `level_at_start`) and held in `Rolls`; a roll does `O(1)` integer work, a pick `O(n)` in the table size
   (at most 8 spawn entries in shipped content, `unverified`). Blended tables are cached per (table, entropy) in the session so a 60-frame
   session blends each table once. Repeated trials fold in closed form where the caller does not need each trial:
   `expected_count(n, p) = floor(n * p / S)` plus one rounding roll for the remainder (the idea of `sigilScaledQty`), `O(1)`; the 60-trial
   pet drop (`QueuedSessionStarter.kt:744,1285`) can use one draw against `1 - (1 - p)^60` computed in `u128` integers instead of 60
   draws; both are expectation-preserving cheaper alternatives offered to the callers, not required for parity.
6. **Streams.** The save stores a master seed (`u64`). `Rolls` for a session use `fork(master, domain, counter)`, a pure mixing of the
   three (SplitMix64 style), so streams are independent of how many draws another session took, and a replay needs only the seed. Day
   generation (quests, guild, mercenary pool, inn) forks `(world_seed, domain, day)` (decided 2026-12-10): the world seed defaults to the
   save's master seed, and the host may supply a shared world seed and the day boundary (UTC) from outside, for a future multiplayer
   server or global events; the SDK itself does no networking. A set already generated stays until its reset, so connecting to a server
   cannot reroll it. See Deviation 4.
7. **Range roll.** `range(min, max)` draws an unbiased integer in `[min, max]` by rejection sampling on `u64`; it never calls entropy.
   `min == max` returns without a draw (as `CombatSimulator.kt:236-237` does by branching), so a fixed quantity does not advance the
   stream.
8. **Entropy sources.** `e = clamp(variable `entropy` + Σ Entropy modifier terms, 0, S)`; the modifier is an `add` kind written as a
   fraction (0.0-1.0) like a chance and converted by `Chance::from_f64`. `ChaosIntervention` is a `mul`/`add` kind on the chaos chance.
   Both join the modifier stack of `core/modifiers` as two new `ModifierKind` values (two new kinds; the total count depends on the landing order of the Phase 3 proposals, which also add `EffectDuration`, `ApplyFailChance`, `PouchSlots`, `OfflineCap` and `OfflineEfficiency`).

### Engine integration

- **Commands:** none new. Every command that rolls (collect, start session, craft, claim a quest) draws from its session stream. The
  host supplies the seed once, at `new_save` (or import), as input; it is not a per-command parameter.
- **Events:** `Event::ChaosIntervened { table: TableRef, extra: Vec<Key> }` so a client can show "lucky!" or "unlucky!" (chaos intervention is neutral);
  emitted only when an intervention changed an outcome. No event for plain rolls.
- **Views:** an `EntropyView { entropy, chance_scale, chaos_chance }` for the Bonuses screen (the `Entropy` and `ChaosIntervention` terms
  with their trace like any modifier). Chance views convert with `to_f64` for display only.
- **State touched:** the save stores `chance_scale`, `master_seed` and the stream counter; no per-roll state is stored.

### Content

- **No schema change to the JSON values:** `chance`, `note_chance_per_frame`, `drop_rate`, `pet_chance`,
  `secondary_material_save_chance`, `idle_ticket_bonus_chance` stay floats 0.0-1.0; weights stay integers.
- **Loader change:** the loader converts chance fields to `Chance` for a given `ChanceScale`, so a `Content` is built for one scale.
  Two saves with different scales need two `Content` instances (cheap: only the chance fields differ). Writing content back serialises
  `to_f64`, so a round trip of the shipped content is byte-identical at the default scale (test below).
- **New table fields:** `chaos_intervention: bool` (default true) on a weighted table, `exclusive: <group>` on a table entry. The shipped
  weighted tables are the enemy spawn lists. Decided 2026-12-10: a spawn table sets chaos intervention itself (`off`, or on with its own
  `max_extra`); an extra outcome is a **reinforcement**, an enemy queued to fight right after the current one. An **ambush** (several at
  once) needs multi-enemy combat and is a later option. Reinforcements from chaos intervention and from luck (`core/luck`) share one cap
  per encounter. **`encounter_rate` is removed** from the schema, content, validator and the tower plan (decided 2026-12-10: no code
  reads it in Android, and it confuses readers; it comes back through a proposal if pacing is ever wanted).
- **New variables** in `variables.json` (`core/modifier-activation`, M11), all with the required `doc`: `chance_scale` (10 000),
  `entropy` (0), `chaos_intervention_max` (0.5), `chaos_intervention_max_extra` (1). New curve in `curves.json` (M10): the default
  `chaos_intervention` curve. M10 allows `linear`, `table` and `diminishing` and no `pow`; `max * e^2` is a product of the argument with
  itself (only `*`, so it is deterministic), so this proposal adds one **form**, `quadratic { coefficient }` (`s = coefficient * n * n`,
  with `n` read as `e / S`); `core/modifier-activation` lists it (decided 2026-12-10).
- **Literals in code become content.** The fixed chances listed under *Origin* (fishing gate 0.8, pet 1/1000, pity denominators, crit
  and special chance, jackpots) are rows of the content tables that own them or named variables, not Rust constants, so entropy and
  validation see them. Which table owns each is left to the proposals of the unit that rolls it.
- **Validator rules** (V56-V59: V42-V54 belong to `core/modifier-activation.md` and V55 to `core/content-reference.md`; shift if those are not accepted first):

| Id | Severity | Rule |
|---|---|---|
| V56 | error | A chance field is not a finite number in `[0.0, 1.0]`; `chance_scale` is not an integer in `2..=2^24`; `entropy` is outside `[0, 1]`; `chaos_intervention_max` is outside `[0, 1]`; `chaos_intervention_max_extra` is 0 with `chaos_intervention` left on (write `false` instead). |
| V57 | warning | A chance converts with a relative error above 1% at the loaded `chance_scale` (the scale is too coarse for the rarest chance), or was clamped to 1 unit or `scale - 1`. |
| V58 | error | A weighted table has no entry, a weight total of 0, or `n * sum * scale` that does not fit `u64`; an `exclusive` group has a single member (dead content). |
| V59 | warning | A weighted table has a single entry with `chaos_intervention` left on (it can never yield a second outcome). |

### Order of work (Phase 3, see ADR 0009)

1. `ChanceScale`, `Chance`, the load conversion and the `Defaults` struct; the `Rng` port with the seeded implementation and `fork`.
2. `Rolls::chance`, `range`, `fraction` and `pick` with entropy blending (pure integer functions first, tested without an `Rng`).
3. Chaos intervention and the kinds `Entropy` and `ChaosIntervention` once the modifier stack can take them.
4. `expected_count` when `simulate` of [`core/game-clock`](game-clock.md) is built; `fail_chance` of
   [`core/spheres-and-effects`](spheres-and-effects.md) uses `Rolls::chance` and `pick` from step 2. No step needs the other two proposals.

### Determinism & time

- **Randomness:** only the seeded `Rng` port of Phase 3. No `Random.Default`, no OS entropy inside the SDK: the host passes the seed.
  `clippy.toml` already forbids wall-clock and global randomness in the SDK crates (`docs/process/testing.md`, determinism rules).
- **Arithmetic:** blend, chaos chance, table walk and range are `u64`/`u128` integer; the only float is the load conversion and the
  `to_f64` view. The chaos curve default is integer; a `curves.json` curve evaluates with IEEE `+ - * /` and is rounded to units once per
  session (M10 rules), so platforms agree.
- **Time:** none. Entropy is a stack value, not a clock value. A timed effect that grants entropy (a potion) ends through the active set of
  `core/spheres-and-effects` on the game clock of `core/game-clock`; a running session keeps the entropy it started with.

### Text

- No new player text keys beyond clients labelling the two modifier kinds (`modifier_kind_entropy`, `modifier_kind_chaos_intervention`,
  client resources) and the `ChaosIntervened` event. The author-facing `doc` of the new variables and curve is English and never shown
  to players.

### Persistence

- **New save fields:** `chance_scale` (u32, fixed at creation), `master_seed` (u64), `stream_counter` (u64). Entropy is derived (variable
  plus modifiers), not saved.
- **Android import:** `import_android_export` sets `chance_scale` to the default, draws a fresh master seed from the host-supplied seed,
  and keeps already-simulated sessions as they are (their frames are stored results, not re-rolled). Pet battle seeds
  (`PetArenaRepository.kt:203`) are kept for replay only if the pet-battle proposal adopts Kotlin's `Random(seed)` stream, which this
  proposal does not. Decided 2026-12-10: imported battles keep their stored frames and are marked `replay: frames_only`; they are shown,
  never re-simulated.

### Deviations

1. **Integer rolls instead of `nextDouble`.** A chance becomes a `u32` on `chance_scale`, the roll an integer draw. Individual outcomes
   differ from Android for the same seed (different generator, no `Random` algorithm port); distributions match within the scale's
   precision. Player-visible: none in distribution; a drop that Android rolled at `0.00015` is `0.0002` or `0.0001` here (rounded), which
   V57 reports.
2. **Seeded, forked streams instead of the global `Random`.** Android simulations are unseeded; the SDK is deterministic per seed.
   Player-visible: a save can be replayed; there is no way to "re-roll" by restarting a session (the stream advances per session).
3. **Entropy and chaos intervention are new.** Entropy defaults to 0, so a player sees no change until some content raises it.
4. **Day-seeded generation uses the save's master seed, not the calendar day alone.** Android gives every player the same daily and
   weekly quests, the same guild pool and mercenary pool (`DailyQuestRepository.kt:100`, `WeeklyQuestRepository.kt:112`,
   `GuildRepository.kt:716`, `MercenaryRepository.kt:41`). Under this proposal they differ per save. Player-visible: players comparing
   the daily quests of two accounts see different ones. Decided 2026-12-10: per save by default, with a host-supplied world seed for
   anything that must be shared (a multiplayer server, global achievements).
5. **Fixed literals move into content** (see Content). Behaviour is the same unless authors change them.
6. **Float chances in `Float`** (`TownRepository.kt:131-181`) are summed as `Float` in Android and compared with `nextFloat()`; the SDK
   sums them in `f64`, converts once and compares integers. Player-visible: a building chance sum differs in the last binary digits
   only, below the scale's precision.

### Alternatives

- **Float chances with a seeded float draw.** Closest to Android, but float comparison and blending are less portable than integers
  and a chance has no fixed precision; rejected by decision C1.
- **A fixed global scale (no per-save `chance_scale`).** Simpler, but one save could not use a finer scale for rare drops; the variable
  costs one field and a per-scale `Content`. Rejected by decision C1.
- **Blend toward the mean in chance space only, no table blending.** Cheaper, but then spawn tables would ignore entropy; rejected by C3.
- **Chaos intervention as "bonus roll"/"double drop".** Rejected: it is neutral (the extra outcome can be a bad one) and it is a
  resolution rule, not a drop rule (glossary).
- **Port Kotlin's `Random` (XorWow) exactly** so seeded Android tests give identical numbers. Possible and cheap for a test-only
  generator, but it would tie production rolls to Kotlin's algorithm; not chosen, parity is statistical.
- **Closed-form or fully expected-value settlement for all trials.** Offered (`expected_count`) for offline settlement and large
  trial counts; kept optional so live sessions stay stochastic.

### Replaces (adoption)

- **Adoption step.** Step 1 ("pure functions and simulators", `docs/sdk/bindings.md`, Android adoption path) for `sigilScaledQty` and
  every simulator's roll layer, because the helpers are pure given an `Rng`; fully visible only at step 3 (collect and settlement)
  where the engine owns the session stream. Before it the SDK needs: the Phase 3 `Rng` port with a seeded implementation and `fork`;
  `chance_scale` and the other variables as compile-time defaults (below); the `Entropy` and `ChaosIntervention` kinds. Until
  `variables.json` and `curves.json` of `core/modifier-activation` exist, Phase 3 uses compile-time defaults behind the **same names**
  (`chance_scale = 10_000`, `entropy = 0`, `chaos_intervention_max = 5_000` units, `chaos_intervention_max_extra = 1`, the built-in
  integer quadratic) in one `Defaults` struct; when the tables land the struct is filled from content instead and nothing else
  changes. Phase 3 needs neither currencies (`Grant`), nor sockets, nor activation to start: the helpers have no dependency on them.
- **Removed from Android:** every `import kotlin.random.Random` and `random:` parameter in the rule code: `simulator/SkillSimulator.kt`
  (`:13,62,133,190,260,334` and the roll sites above), `CombatSimulator.kt` (`:10,56,435,112,540`), `ThievingSimulator.kt`,
  `SkillingDungeonSimulator.kt`, `MercantileSimulator.kt`, `PetBattle.kt`, `CarnivalSimulator.kt` (not read; `unverified`), the roll
  sites of `PlayerRepository.kt:88-93,553-555` (`sigilScaledQty`, treasure), `FarmingRepository.kt:164,186,200`,
  `SlayerRepository.kt:65,141`, `MonumentRepository.kt:115,141`, `DailyQuestRepository.kt:100,214`, `WeeklyQuestRepository.kt:112,243`,
  `GuildRepository.kt:582,716`, `MercenaryRepository.kt:41`, `QueuedSessionStarter.kt:744,1265,1285`, the save-chance roll of
  `CraftingViewModel.kt:915,926` and `SkillsViewModel.kt:1638`. The float chance fields of the JSON assets in `assets/data/` move to SDK
  content unchanged in value.
- **Stays in Android:** (1) the source of a fresh seed when the player creates a save or imports one (`SecureRandom`/`Random.nextLong()`),
  passed to the engine once; (2) UI-only randomness in mini-games that has no rule outcome, such as the cup shuffle and sequence
  generation of `CarnivalViewModel.kt:356,417-536` (classification `unverified`: it belongs to the carnival proposals and may move
  with them); (3) rendering of "lucky/unlucky" feedback from `Event::ChaosIntervened`; (4) the Bonuses composables that display the two
  new modifier kinds.
- **Kotlin-facing surface** (UniFFI sketch; coarse, data crosses, errors as enums):

```kotlin
// package uniffi.if_ffi
data class NewSaveRequest(val seed: ULong, val chanceScale: UInt? /* null = content default */, /* ... */)
data class EntropyView(val entropy: UInt, val chanceScale: UInt, val luckChance: UInt)
enum class ModifierKind { /* existing */ ENTROPY, CHAOS_INTERVENTION }
sealed class Event { /* existing */ data class ChaosIntervened(val table: TableRef, val extra: List<String>) : Event() }
enum class ContentWarningKind { /* existing */ CHANCE_TOO_COARSE, CHANCE_CLAMPED }
// Engine: fun view(query: ViewQuery): View   // ViewQuery.Entropy -> View.Entropy(EntropyView)
```

  There is **no** `Rng` or `roll` function on the Kotlin side: rolls happen inside engine commands, so a Kotlin caller cannot bypass
  entropy.
- **Call-site changes:**
  - `QueuedSessionStarter.kt:744,1265,1285` (pet drop over 60 frames): the session start calls the engine; no `Random` in Kotlin.
  - `CombatViewModel.kt:1280` (`random = Random.Default`): the argument disappears; combat sessions start through the engine command.
  - `CraftingViewModel.kt:915,926`, `SkillsViewModel.kt:1638` (`Random.nextFloat() >= saveChance`): the craft command returns the
    consumed materials; the roll moves into the SDK.
  - `PlayerRepository.sigilScaledQty` (`:88-93`): replaced by the SDK function with the `Rolls::fraction` helper;
    `SigilScaledQtyTest` keeps its boundary cases.
  - Quest, guild, mercenary and inn generation: through the engine of their own proposals; they receive the `(master, domain, day)`
    stream, not `Random(today)`.
  - `PetArenaRepository.kt:203,220-226`: the seed becomes an engine-held stream; replay needs the stored fork inputs, not a Kotlin
    `Random(seed)`; imported battles are `replay: frames_only` (decided 2026-12-10).
- **Behaviour change for players:** none in the rates (up to rounding at the chance scale, reported by V57); no entropy by default. See
  Deviations 1-6: outcomes for a given moment differ from Android (different numbers), saves are reproducible from a seed, and daily
  generation is per save instead of shared.
- **Data migration:** no Room table changes for rolls. The imported save gains `chance_scale`, `master_seed`, `stream_counter` through
  `import_android_export` (defaults and a host seed). Stored session frames are kept as they are.

## Parity tests

`reinterpreted`: the tests below define the new behaviour. Android tests that stay meaningful against the SDK-backed wrapper:

- `app/src/test/kotlin/com/fantasyidler/simulator/SkillSimulatorRngTest.kt`: "a chance of 1 always drops and 0 never drops regardless of
  seed" (`:53-62`), fixed-range xp is deterministic (`:81-87`), and the range invariants pass unchanged. The "same seed gives an
  identical run" tests (`:41-46,92-95,103-104`) pass as determinism tests; any test that pins specific rolled numbers for a seed does not
  carry over (`unverified`: not every test file was read).
- `app/src/test/kotlin/com/fantasyidler/repository/SigilScaledQtyTest.kt` and `crates/if-core/tests/sigil_scaled_qty.rs`: boundary
  cases of the rounding roll keep their meaning (`u < fraction` becomes `fraction()`); the SDK test must keep "never below qty".
- `CombatSimulatorTest`, `SkillingDungeonSimulatorTest`, `MercantileSimulatorTest`, `PetBattleTest`, `BossRuneChainTest`,
  `BossDeathDiedFlagTest`: range and invariant assertions are kept; assertions that depend on the exact `Random` stream are rewritten as
  statistical checks (Phase 4).

New SDK tests:

- **Conversion.** `0.0 -> 0`, `1.0 -> S`, `0.0002 -> 2`, `0.00001 -> 1` (clamped, V57), `0.99999 -> S - 1` (clamped), `1.5`, `-0.1`, `NaN`
  rejected; round to nearest on `0.00025` at `S = 10 000` (half-up, documented); the shipped content loads with no V57 at the default
  scale; a round trip of every chance field of `content/` is byte-identical; at `S = 100` the rarest shipped chance warns.
- **Blend chance.** Table over `S in {100, 10 000, 2^24}` and `p in {0, 1, S/2, S-1, S}`, `e in {0, 1, S/2, S-1, S}`: `e = 0` returns `p`;
  `e = S` returns `S / 2`; monotone in `e` toward `S/2`; the worked case `(S = 10 000, e = 5 000, p = 2) -> 2 501`; no overflow at
  `S = 2^24`; `p' ` never leaves `0..=S`.
- **Blend table.** `[8, 1, 1]` at `e = S/2` gives `[170 000, 65 000, 65 000]`; `e = S` gives equal weights; `Σ W = n * sum * S` always;
  a property test over random weights and entropies.
- **Statistical.** For `p = 0.0002`, `N = 5 * 10^6` rolls at `e = 0` fall within 5 standard deviations of `N * p`; at `e = S/2` the
  frequency is within 5 sigma of `0.2501`; at `e = S` within 5 sigma of 0.5; table picks pass a chi-square bound against the blended
  weights; fixed seeds make these tests deterministic.
- **Chaos intervention.** `e = 0` makes no `Rng` draw (assert the stream position is unchanged); the chance at `e = S/2` with default
  curve is 1 250 units; at `max_extra = 1` a pick returns at most two outcomes; `max_extra = 3` at `e = S` returns up to four, never
  repeats an entry (without replacement), and drops an extra that falls into an already-picked `exclusive` group without redrawing;
  `chaos_intervention: false` never intervenes; a one-entry table never intervenes; the `ChaosIntervention` modifier changes the rate
  (measured) but not the outcome distribution of the extra draw; a positive modifier at `e = 0` still gives no intervention.
- **Determinism.** Same seed, same commands: identical state hash on every CI target; sibling streams are independent (consuming draws
  in session A does not change session B's results); `range` is unbiased (chi-square over a range whose size does not divide `2^64`);
  `min == max` consumes no draw.
- **No float in a roll.** A test builds `Rolls` with an `Rng` stub that records draws and asserts every draw is an integer bound; a
  review check (clippy `float_arithmetic` allowed only in `chance.rs` conversion and views).
- **Closed form.** `expected_count(n, p)` for `n = 10 080` and `n = 4 * 10^9` returns in `O(1)` and its mean over many seeds equals
  `n * p / S` within 5 sigma.
- **Modifier kinds.** `crates/if-content/tests/gear_modifiers.rs:46` today asserts `{ "kind": "luck" }` is rejected and `:48` asserts
  `ModifierKind::ALL.len()` is pinned. After this proposal the bare name `"luck"` is the kind reserved by [`core/luck`](luck.md) (`luck`, `anti_luck`), the test
  gains cases that accept `entropy` and `chaos_intervention`, and the pinned length follows the final kind list (it is not fixed here).
- **Content.** One positive and one negative fixture per rule V56-V59.

## Decided (2026-12-10)

1. **Exact 0 and 1.0 chances and weight 0 are exempt** from entropy by rule; no content marker.
2. **The rounding roll is exempt** (`Rolls::fraction`): it is arithmetic. A luck-driven bonus or loss on the final quantity is a separate
   roll owned by [`core/luck`](luck.md).
3. **Luck intervention is renamed chaos intervention** (it is driven by entropy, not by luck, and stays neutral). Spawn tables set it per
   table (`off` or `max_extra`); an extra outcome is a reinforcement; ambush is later. Chaos and luck reinforcements share one cap.
4. **`curves.json` gains the `quadratic` form** (`core/modifier-activation` M10).
5. **Closed-form settlement uses expected values** of entropy, luck and chaos intervention (blended chances plus the expected extra
   outcome), so being offline does not dodge bad luck.
6. **Day seeds are per save**, from `(world_seed, domain, day)`; the host may supply the world seed and the day boundary; generated sets
   stay until their reset.
7. **Imported pet battle replays** show stored frames only (`replay: frames_only`).
8. **Seeded streams** (master seed, `fork`, one stream per session and per day, stored `stream_counter`) are kept.
9. **`encounter_rate` is removed** (todo in the desktop `docs/sdk/todo/phase-3-core-state.md`).

## Open questions

- **Documents outside `proposals/` that should change:** `docs/proposals/core/modifiers.md` (kinds `Entropy`, `ChaosIntervention`, the
  `gear_modifiers.rs:46,48` test), `docs/proposals/core/currencies.md` (failure outcomes as weighted tables of grants use `Rolls::pick`),
  `docs/sdk/state-model.md` (`chance_scale`, `master_seed`, `stream_counter`, world seed), `docs/sdk/engine-api.md`
  (`Event::ChaosIntervened`, `EntropyView`, host-supplied world seed), `docs/sdk/todo/phase-3-core-state.md` (`Rng` gets `fork` and the
  helper layer).
- **Facts not verified:** the per-field counts of the content fields other than the totals above (1 213 occurrences in 58 files for the
  union, 126 weights); that no content row has more than four decimals; the values of the literal chances in code; whether
  `CarnivalSimulator.kt` rolls anything beyond the two hits seen in a grep; the exact line of every `Random` site not listed.

## Decision log

- `2026-12-08` — written and accepted: decided by the authors while grilling the Phase 0-2 open questions (desktop
  `docs/sdk/todo/phase-*.md`). Design items C1-C4 are recorded as the design, not as questions; the points under *Open questions* are
  genuinely undecided.
- `2026-12-09` — consistency pass against `core/spheres-and-effects` and `core/game-clock`: validator ids moved to V56-V59 (V55 belongs to
  `core/content-reference`); the fixed modifier-kind count removed (other Phase 3 proposals add kinds too); `expected_count` assigned to the
  `simulate` strategy; stream forking tagged as a proposed addition; the closed-form open question widened to blended chances.
- `2026-12-10` — authors' decisions on every former open question (see *Decided (2026-12-10)*). Luck intervention renamed **chaos
  intervention** throughout (fields, kinds, event, variables); 0, 1.0, weight 0 and the rounding roll exempt; per-save day seeds with a
  host-supplied world seed; `encounter_rate` removed; luck as an entity stat moved to the new proposal `core/luck`.
- `2026-12-10` — Phase 3 landed the `Rng` port, forked streams, `Chance`/`ChanceScale`, `Rolls` (chance, range, fraction,
  pick with chaos intervention) and the chance variables ([sessions rules](../../domains/sessions/rules.md)). Content
  chance fields stay floats and convert at the roll boundary until the simulators (Phase 4) consume them; the
  `chaos_intervention` and `exclusive` content fields and `expected_count` follow with them.
