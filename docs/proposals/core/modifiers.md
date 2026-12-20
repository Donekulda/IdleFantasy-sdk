# Proposal: Modifiers (scattered multipliers, bonuses and caps)

- **Decision:** adapted (2026-12-06, see Decision log)
- **Fidelity:** reinterpreted
- **Reference:** IdleFantasy-android @ `acb5e30`

## Origin

- **Source:** no single class; the modifier logic is spread over
  - `app/src/main/kotlin/com/fantasyidler/repository/BoostRepository.kt:24-245` (prestige-driven multipliers, the 2x boost,
    caps and floors, `predictionXpMult`);
  - `app/src/main/kotlin/com/fantasyidler/repository/ChurchRepository.kt:34-63` (blessings);
  - `app/src/main/kotlin/com/fantasyidler/repository/PlayerRepository.kt:2300-2398` (`resolveCapeMultiplier`, owned-cape keys,
    prayer cape) and `:1762-1764` (Golden Goose coin multiplier);
  - `app/src/main/kotlin/com/fantasyidler/repository/TownRepository.kt:54-67,185-196` (building bonuses: worker XP, session
    duration);
  - `app/src/main/kotlin/com/fantasyidler/ui/viewmodel/ShopViewModel.kt:326-362` (Mercantile ladder, cape bonus, price floor);
  - the helpers that already have their own proposals: `skills/tool-efficiency.md`, `combat/heirloom-stats.md`,
    `prestige/prestige-boosts.md`, `economy/mercantile-perks.md`.
  The design overview names the problem: "Modifiers are scattered: 2x boost, blessing, prestige nodes, pets, heirlooms, sigils,
  cape, potions are applied in different repositories" (`docs/sdk/overview.md:36` in the desktop repository).
- **Kind:** repository logic (many small functions, no shared type).
- **Purpose:** every number a session produces (XP, items, coins, speed, prices, combat stats) is the base value times a
  stack of bonuses from different sources. The player sees the result and, on the Bonuses screen, a breakdown.
- **Behaviour (what Android does today):**
  1. **There is no single composition order.** Each consumer multiplies what it knows about. Verified examples:
     - XP: `xpMultiplier = boostFactor * blessing * (1 + xp_pct / 100)` as `Double` (`BoostRepository.kt:40-48`), where
       `boostFactor` = 2 if the purchased boost is active and the player is not an ironman, times 2 if the post-prestige boost of
       the skill is active (so 1, 2 or 4; `:32-34`), and `blessing` is the `Float` from `ChurchRepository.xpMultiplier`
       (`1 + (magnitude - 1) * prayerCapeMult`, `ChurchRepository.kt:40-43,60-63`) widened to `Double`. For an ironman the
       purchased boost and the blessing drop out and the prestige part stays (`:45`).
     - Cape XP is a separate factor applied at collection: `capeXpMult = resolveCapeMultiplier(...)` (`HomeViewModel.kt:539`,
       also `:1123,1276`), where `resolveCapeMultiplier = 1 + bestSkillCape + bestGuildCape` scaled by the prestige
       `cape_scaling` for non-combat skills, `1.0` for an ironman (`PlayerRepository.kt:2339-2398`).
     - Yield: `1 + yield_pct / 100` (`BoostRepository.kt:51-52`) and a flow multiplier
       `1 + min(intervals * flow_rate, 100) / 100` (`:55-56`, see `prestige-boosts.md`).
     - Coins: `1 + coin_pct / 100` (`:122-123`), blessing coin `1 + magnitude` (`ChurchRepository.kt:50-53`), goose
       `1 + boost% / 100` (`PlayerRepository.kt:1762-1764`); how the three combine at collection is `unverified`.
     - Tool efficiency: `toolEfficiency(...) * (1 + (tool_eff_pct + per_level_bonus * level) / 100)` as `Float`
       (`QueuedSessionStarter.kt:552`, `BoostRepository.kt:146-148`).
     - Sum-then-clamp kinds: death keep `min(0.10 + (defense + hitpoints) / 100, 0.60)` (`:172-176`); input save
       `min(sum / 100, 0.5)` (`:211-212`); blessing cost `max(1 - pct / 100, 0.5)` (`:195-197`); player session duration
       `max(1 - sum of building reductions, 0.5)` (`TownRepository.kt:190-196`); shop buy price `max(1f - tradePct / 100f -
       capeBonus, 0.50f)` and sell `1f + tradePct / 100f + capeBonus` then `* sellPriceMult` (`ShopViewModel.kt:326-348`).
     - Building worker XP is a product over all buildings of `1 + bonus` (`TownRepository.kt:55-67`).
     - Flat bonuses: combat stats `combat_stat_flat + round(per_level_bonus * level)` (`BoostRepository.kt:62-66`), potion
       `+ potion_bonus_flat` per stat (`:204-208`); percentages applied to integers truncate (`(v * (1 + pct / 100)).toInt()`,
       `:165-170,183-188`).
  2. **Who is switched off where** is encoded ad hoc: ironman drops purchased boosts and blessings but keeps earned prestige
     effects (`BoostRepository.kt:29-31,43-45`, `resolveCapeMultiplier` returns 1.0); Elder Isle and ironman sessions run at
     base rates in the *prediction* (`predictionXpMult`, `:238-245`) and the payout code repeats the guards.
  3. **Rounding and numeric width differ per place** (`Double` for XP and prestige, `Float` for tools, blessings, shop, tower;
     `toInt()` vs `roundToInt()`), and clamps sit at the call sites.
  4. **Expiry is evaluated with a clock inside the helper** (`BoostRepository.kt:32` default `now = System.currentTimeMillis()`,
     `ChurchRepository.kt:36`).
  5. **Gear boosts exist as nine tool fields and the cape fields.** `EquipmentData` carries the nine `*_efficiency` fields
     (`app/src/main/kotlin/com/fantasyidler/data/json/EquipmentData.kt:24-32`), the cape fields `cape_skill` / `cape_bonus`
     (`:33-34`, resolved by `resolveCapeMultiplier`, item 1) and the combat stat bonuses (`:13-19`); there is no other gear
     boost for XP, yield or coins. The nine efficiency fields are read in 11 files (108 matches, UI, `ToolEfficiency.kt` and
     `HeirloomStats.kt` included).
- **Inputs / data:** `PlayerFlags` (boost timestamps, blessing, prestige maps, town tiers, pets, ironman), equipment (capes),
  content (`blessings.json`, `prestige_paths.json`, `buildings.json`, `equipment.json`).
- **State & side effects:** none from the helpers; results feed the simulators and the UI.
- **Callers:** `BoostRepository` is injected into `HomeViewModel`, `SkillsViewModel`, `QueuedSessionStarter`,
  `WorkerQueuedSessionStarter`, `PlayerRepository`, `FarmingRepository`, `SlayerRepository`, `BoneAltarViewModel`,
  `CarnivalViewModel`, `CombatViewModel`, `ShopViewModel` and others (`BoostRepository.kt` has about 30 accessors); the call
  sites are listed in `prestige-boosts.md`; the cape resolver is called at `HomeViewModel.kt:539,1123,1276`,
  `QueuedSessionStarter.kt:529`, `WorkerQueuedSessionStarter.kt:86-91`, `SlayerRepository.kt:176,229`,
  `BoneAltarViewModel.kt:134`, `CarnivalViewModel.kt:192`, `FarmingRepository.kt:148`.
- **Platform coupling:** `System.currentTimeMillis()` as default argument; Hilt injection; otherwise pure.

## Proposal

- **Target:** `if-core`, module `modifiers` (`sdk/crates/if-core/src/modifiers/{mod,kind,stack,gear}.rs`), with the already
  proposed submodules `modifiers::heirloom` and `modifiers::tool` next to it; the **content vocabulary** (`ModifierKind`,
  `ModifierScope`, `CombatStat`, `GearModifier`, `EquipSlot`) lives in `if-content` because `EquipmentData` must name it, and is
  re-exported by `if-core::modifiers`. This is the "one `modifiers` module with a fixed, tested composition order" of
  `docs/sdk/overview.md:36`. **Phase 1 scope (decided 2026-12-06):** the types, the composition and its tests; for gear the
  content shape, the folding of the legacy `*_efficiency` fields, the validator rules and one pure
  `gear_modifiers(equipment)` function that returns `Modifier` values. **No engine wiring** (that is Phase 3) and no other
  source is wired (no prestige, blessing, cape, pet, town or boost reads state yet). Equipment sets, an original SDK feature
  with no Android counterpart, are specified in [`docs/design/equipment-modifiers-and-sets.md`](../../design/equipment-modifiers-and-sets.md);
  their modifiers enter this stack with source `Gear`.
- **Replaces:**
  - **Adoption step:** step 3 ("collect/settlement and modifiers", `docs/sdk/bindings.md`). The skeleton replaces nothing in
    Android at phase 1; it defines where each Android function lands. The gear content (folded `modifiers`, `tags`) arrives with
    the content swap at step 2 (the generated `EquipmentData` record changes shape, see Call-site changes). Needs before step 3:
    the sources (each its own proposal: prestige, blessings, capes, pets, town), session planning and settlement in the SDK, and
    the state sub-structures they read.
  - **Removed from Android (at step 3):** `BoostRepository.kt:24-245` (whole class and `predictionXpMult`); the cape helpers
    `PlayerRepository.kt:2300-2398` and `gooseCoinMultiplier` (`:1762-1764`); `ChurchRepository.kt:40-63` (the multiplier part;
    the purchase and activation flow stays until the church moves); `TownRepository.kt:54-67,185-196`; the price arithmetic in
    `ShopViewModel.kt:326-362`. Mapping of each Android function to a kind and source is the table below. The nine `*Efficiency`
    properties of `EquipmentData.kt` disappear at step 2 (folded into `modifiers`).
  - **Stays in Android:** buying the 2x boost, activating a blessing, equipping capes and pets (state changes through
    commands); the Bonuses tab composables (`BonusesTab.kt`); notification of expiry (`BuffNotificationScheduler`, driven by
    `next_wakeup()`/events); all display strings. Labels for kinds and sources are built by the client from stable text keys
    (`modifier_kind_<name>`, `modifier_source_<name>`); content stores keys only.
  - **Kotlin-facing surface:** nothing per modifier. Simulation reads the stack inside the engine. For the Bonuses screen
    one coarse query returns the breakdown as data (counts and levels cross as Kotlin `Int`/`Long`; unsigned Rust values
    saturate, decision 3):

```kotlin
// Generated by UniFFI (package uniffi.if_ffi); on Engine (step 3: engine fed with a snapshot per operation)
enum class ModifierKind { XP, YIELD, COINS, TOOL_EFFICIENCY, SESSION_DURATION, BONUS_ROLL, DEATH_KEEP, INPUT_SAVE,
                          BUY_PRICE, SELL_PRICE, BLESSING_COST, BLESSING_DURATION, WORKER_XP,
                          DAMAGE_DEALT, DAMAGE_TAKEN, COMBAT_STAT /* closed vocabulary, grows as sources are wired */ }
enum class CombatStat { ATTACK_BONUS, STRENGTH_BONUS, DEFENSE_BONUS, RANGED_ATTACK_BONUS, RANGED_STRENGTH_BONUS,
                        MAGIC_ATTACK_BONUS, MAGIC_DAMAGE_BONUS /* the stat fields of EquipmentData */ }
sealed class ModifierScope { object Global; data class Skill(val skill: String); data class Stat(val stat: CombatStat) }
// Only the order Android fixes (boost, blessing, prestige) plus Gear; other sources get a rank when they are wired.
enum class ModifierSource { BOOST_2X, POST_PRESTIGE_BOOST, BLESSING, PRESTIGE, GEAR }
enum class ModifierOp { ADD, MUL }
sealed class Provenance { object None; data class Item(val item: String); data class SetBonus(val set: String, val pieces: Int) }
data class ModifierStep(val source: ModifierSource, val op: ModifierOp, val value: Double, val valueAfter: Double,
                        val provenance: Provenance, val skipped: SkipReason?,   // e.g. SkipReason.IRONMAN, ELDER_ISLE
                        val clampedHere: Boolean)
data class ModifierBreakdown(val kind: ModifierKind, val base: Double, val value: Double, val clamped: ClampSide?,
                             val steps: List<ModifierStep>)
class Engine {
    fun modifierBreakdown(kind: ModifierKind, scope: ModifierScope): ModifierBreakdown
}
```

  - **Call-site changes:**
    - *At step 2 (content swap):* the nine `*Efficiency` properties of `EquipmentData` (read in `EquipmentComponents.kt`,
      `SkillsScreen.kt`, `WorkerSkillsScreen.kt`, `ArmoryTab.kt`, `InventoryViewModel.kt`, `SkillsViewModel.kt`,
      `WorkerSkillsViewModel.kt`, `ToolEfficiency.kt`, `HeirloomStats.kt`; 108 matches in 11 files, counted by search) are replaced
      by lookups of the `tool_efficiency` modifier of the right skill; the wrapper offers one extension
      `EquipmentData.efficiencyFor(skill)` so the UI files change one expression each. `HeirloomStatsTest.kt` builds
      `EquipmentData(...)` with `miningEfficiency = ...` (4 matches) and must be adapted to pass `modifiers`; it is therefore not
      "unchanged" for the pickaxe case (`:74-79`).
    - *At step 3:* `BoostRepository.xpMultiplier/yieldMultiplier/flowMultiplier/coinMultiplier/toolEffMultiplier/
      deathKeepFraction/inputSaveFraction/...` (about 30 methods, `BoostRepository.kt:40-224`) are no longer called: the planner
      and settlement inside the engine resolve the stack. `ShopViewModel.kt:326-362` reads `ShopView` prices from the engine.
      `resolveCapeMultiplier` call sites (list above) disappear with the collect functions; `BonusesTab.kt` reads
      `modifierBreakdown`. Until then, nothing else changes.
  - **Behaviour change for players:** none intended for the Android sources (they are wired faithfully later and checked against
    Android functions, see Parity tests). Differences that can surface: (a) results that depended on the old ad hoc order of
    `Float`/`Double` operations can differ in the last bit; the 9-decimal rounding makes them identical at every displayed or
    truncated value except exactly at an integer boundary (Deviation 4); (b) gear can now carry boosts of any kind (new content
    only, nothing in shipped content changes); (c) the town duration reduction is expressed as a speed (Deviation 9) with the
    same resulting durations.
  - **Data migration:** none for saves. The inputs are existing flags (`xp_boost_expires_at`, blessing, prestige, town tiers, ...)
    read by the future source modules. Content: `equipment.json` is read with the nine legacy fields folded into `modifiers`
    at load (Android JSON stays importable); the SDK's own copy may be written in the new form.
- **Mapping Android -> SDK kind (target, to be wired by the source proposals; `unverified` marks composition not traced).**
  Add terms are summed, Mul terms multiplied in sequence, `value = (base + sum of adds) * product of muls`, rounded to 9
  decimals, then clamped. Time boosts are speed multipliers everywhere (`2.0` = twice as fast; duration = base / speed).

| Android function | Kind | Combine | Terms | Bounds |
|---|---|---|---|---|
| `xpMultiplier` `BoostRepository.kt:40-48` | `Xp` | base 1.0 + adds, then muls | Boost2x (purchased, not ironman), PostPrestigeBoost, Blessing (not ironman), Prestige `Mul(1 + pct/100)`, Gear (Add, percentage points); Cape separately at collect (`HomeViewModel.kt:539`) | floor 0 |
| `yieldMultiplier`, `flowMultiplier` `:51-56` | `Yield` | as above | Prestige `Mul(1 + pct/100)`, Flow (capped inside the factor), Gear | floor 0 |
| `coinMultiplier` `:122-123`, `ChurchRepository.kt:50-53`, `PlayerRepository.kt:1762` | `Coins` | as above | Prestige, Blessing, Goose pet (composition `unverified`), Gear | none |
| `toolEffMultiplier` `:146-148` + `toolEfficiency` | `ToolEfficiency` | muls | Gear (`modifiers::tool`, default op `mul`), Prestige `Mul(1 + (pct + per_level * level)/100)` | speed floor 0.1 |
| `playerSessionDurationMultiplier` `TownRepository.kt:190-196` | `SessionDuration` (a speed) | muls | Town, converted to one speed term `1 / (1 - sum of reductions)` (Deviation 9), Gear | speed floor 0.1 on the kind; Android's duration floor 0.5 (speed max 2.0) is a clamp on the **Town source only**, not on the kind (Deviation 9), so gear and sets can exceed 2.0 |
| `workerXpMultiplier` `:55-67` | `WorkerXp` | muls | Town | none |
| `deathKeepFraction` `:172-176` | `DeathKeep` | add, base 0.10 | Prestige (defense, hitpoints) | max 0.60 |
| `inputSaveFraction` `:211-212` | `InputSave` | add, base 0 | Prestige | max 0.5 |
| `blessingCostMultiplier` `:195-197` | `BlessingCost` | add, base 1.0 | Prestige | min 0.5 |
| `mercantileBuyDiscount` `ShopViewModel.kt:341-345` | `BuyPrice` | add, base 1.0 | Mercantile, Cape | min 0.50 |
| `mercantileSellBonus` `:347-348` and `sellPriceMult` `BoostRepository.kt:223-224` | `SellPrice` | add then mul | Mercantile + Cape (add), Prestige (mul) | none |
| `combatStatBonus` `:62-66`, `potionBonusFlat` `:200-208` | `CombatStat` scoped by `CombatStat`, flat | add (integers) | Prestige, Potion, Gear | none |
| (new, no Android source) | `DamageDealt`, `DamageTaken` | as `Xp`-style percent kinds | Gear (and later sources); accepted by content and the stack in Phase 1, wired into simulators in roadmap phase 4 | floor 0 |

- **Shape:** types and one composition function; Rust sketch only.

```rust
// if-content/src/schema/modifiers.rs  (content vocabulary, strict parsing; re-exported by if-core::modifiers)
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ModifierKind {
    Xp, Yield, Coins, ToolEfficiency, SessionDuration, BonusRoll, DeathKeep, InputSave,
    BuyPrice, SellPrice, BlessingCost, BlessingDuration, WorkerXp,
    DamageDealt, DamageTaken,   // combat kinds: accepted now, wired into simulators in roadmap phase 4
    CombatStat,                 // targets one stat through `GearModifier::stat` / `ModifierScope::Stat`
}
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CombatStat { AttackBonus, StrengthBonus, DefenseBonus, RangedAttackBonus, RangedStrengthBonus,
                      MagicAttackBonus, MagicDamageBonus }
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModifierOp { Add, Mul }

/// One gear boost entry of `EquipmentData::modifiers`. Any `ModifierKind` may be boosted by any equipment; per-kind caps
/// still apply in the stack. Narrower scopes (a single activity or resource) are deferred.
pub struct GearModifier {
    pub kind: ModifierKind,
    pub skill: Option<SkillId>,        // None = global; Some = one skill. Not allowed for kind combat_stat
    pub stat: Option<CombatStat>,      // required for kind combat_stat, forbidden otherwise
    pub op: Option<ModifierOp>,        // omitted only where the kind has a default: tool_efficiency -> mul; xp, yield, coins -> add
    pub value: ModifierValue,
}
/// `value` (ordinary gear) or the `base`+`max` pair (heirlooms: item level 1 and item level MAX_LEVEL, lerped by resolve).
pub enum ModifierValue { Fixed(f64), Scaled { base: f64, max: f64 } }
// Content units: xp/yield/coins `add` values are PERCENTAGE POINTS (5 = +5 pp, converted to 0.05 in the stack);
// `mul` values are factors; combat_stat values are flat. Each kind's unit is fixed in KindSpec.

// if-core/src/modifiers/kind.rs
/// How the terms of a kind are combined and bounded; one row per kind, fixed in code.
pub struct KindSpec {
    pub base: f64,                // 1.0 for multipliers, 0.10 for DeathKeep, 0.0 for InputSave
    pub default_op: Option<ModifierOp>,   // Some for tool_efficiency (Mul), xp/yield/coins (Add)
    pub unit: ValueUnit,          // Percent (content points / 100) | Factor | Flat
    pub min: Option<f64>,         // floors: xp/yield >= 0.0, speed kinds >= 0.1; Android caps otherwise
    pub max: Option<f64>,
    pub value_range: fn(ModifierOp) -> RangeInclusive<f64>,   // what content may author (negatives are legal: penalties)
    pub rounding: Rounding,       // advice for the consumer: None, Trunc, Round (f32/f64 `round`, decision 4)
}
pub enum Rounding { None, Trunc, Round }
impl ModifierKind { pub fn spec(self) -> KindSpec; }
// There is no Precision column: the stack composes in f64 (Deviation 4).

// if-core/src/modifiers/stack.rs
/// Fixed order (decided 2026-12-06): boost, blessing, prestige, gear. `rank()` is the multiplication and addition order,
/// never insertion order. Gear ranks after Prestige; because add terms are summed before mul terms the rank only decides
/// the trace order and ties, not the result of a sum. Phase 1 ships only this order (the one Android fixes plus Gear);
/// every other source gets a rank, with gaps left in the numbers, when it is wired.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ModifierSource { Boost2x, PostPrestigeBoost, Blessing, Prestige, Gear }
impl ModifierSource { pub const fn rank(self) -> u16; }   // 10, 20, 30, 40, 50 (gaps between kept for later sources)

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Op { Add(f64), Mul(f64) }   // Add: in the kind's stack unit (a fraction for Percent kinds); Mul: independent factor

pub enum Origin { Earned, Purchased }          // purchased terms are inert for ironmen

pub enum ModifierScope { Global, Skill(SkillId), Stat(CombatStat) }
pub enum Provenance { None, Item(ItemId), SetBonus { set: SetKey, pieces: u32 } }   // for the trace

#[derive(Clone, Debug, PartialEq)]
pub struct Modifier {
    pub kind: ModifierKind,
    pub source: ModifierSource,
    pub scope: ModifierScope,
    pub op: Op,
    pub origin: Origin,
    pub on_elder_isle: bool,                   // false: ignored while on the isle
    pub provenance: Provenance,
}

pub struct ModifierContext { pub ironman: bool, pub on_elder_isle: bool }

pub struct Resolved { pub value: f64, pub clamped: Option<ClampSide>, pub trace: Vec<TraceStep> }
pub enum ClampSide { Min, Max }
pub struct TraceStep { pub source: ModifierSource, pub op: Op, pub value_after: f64, pub provenance: Provenance,
                       pub skipped: Option<SkipReason>, pub clamped_here: bool }
pub enum SkipReason { Ironman, ElderIsle, OtherScope }

#[derive(Clone, Debug, Default)]
pub struct ModifierStack { /* Vec<Modifier>, kept sorted by (kind, source.rank(), tie key, insertion index) */ }
impl ModifierStack {
    pub fn push(&mut self, m: Modifier);
    /// 1. drop terms by context and scope; 2. v = base + sum of Add terms (rank order); 3. v = v * product of Mul terms,
    /// in sequence (Mul 2 and Mul 2 give x4); 4. round to 9 decimals; 5. clamp to the kind's [min, max], recording the side.
    /// Rounding to the consumer's unit (trunc, round) is the caller's. Composition is in f64.
    pub fn resolve(&self, kind: ModifierKind, scope: &ModifierScope, base: Option<f64>, ctx: &ModifierContext) -> Resolved;
}

// if-core/src/modifiers/gear.rs  (pure; Phase 1)
/// One `Modifier` per gear entry of the given equipped items (heirlooms already resolved, `combat/heirloom-stats.md`),
/// source `Gear`, `Provenance::Item`. Percent-unit `add` values are converted from percentage points; the default op is
/// applied. It does not look at sets (`docs/design/equipment-modifiers-and-sets.md`) and wires nothing.
/// `working_skill`: when `Some(S)`, the entries of kind `tool_efficiency` scoped to `Skill(S)` are LEFT OUT (the planner
/// takes their tier-adjusted values from `modifiers::tool::tool_modifiers`, so nothing is applied twice, decided
/// 2026-12-06, `skills/tool-efficiency.md`); every other entry, global `tool_efficiency` included, is emitted unchanged.
/// `None` omits nothing. There is no slot in the signature: positions are a state-model concern, not content.
pub fn gear_modifiers<'c>(equipped: impl IntoIterator<Item = (&'c ItemId, &'c EquipmentData)>,
                          working_skill: Option<&SkillId>) -> Vec<Modifier>;
```

- **Gear modifier content (decided 2026-12-06).** `EquipmentData` gains `modifiers: Vec<GearModifier>` and `tags` (see
  `combat/heirloom-stats.md`, the design document and [ADR 0003](../../architecture/decisions/0003-equipment-modifiers-tags-and-sets.md);
  there is no `heirloom_slot`). The `tool_efficiency` kind is **scope-driven**: its scope is one skill or global; a
  skill-scoped entry receives the tier bonus in `modifiers::tool` (`skills/tool-efficiency.md`), a global one never. JSON:

```json
"modifiers": [
  { "kind": "xp", "skill": "mining", "value": 5 },                        // op defaults to add, 5 percentage points
  { "kind": "tool_efficiency", "skill": "mining", "value": 2.0 },         // op defaults to mul
  { "kind": "damage_taken", "op": "mul", "value": 0.95 },                 // global, op stated (no default for this kind)
  { "kind": "combat_stat", "stat": "strength_bonus", "op": "add", "value": 3 },
  { "kind": "tool_efficiency", "skill": "mining", "base": 1.25, "max": 5.25 }   // heirloom: level 1 / level MAX_LEVEL
]
```

  **Folding of legacy fields at load** (like `requires`/`traits` in ADR 0002): each non-null `*_efficiency` field becomes
  `{ kind: tool_efficiency, skill: <mining|woodcutting|fishing|farming|smithing|firemaking|agility|cooking|thieving>, op: mul,
  value: <field> }`; for an heirloom the `base` is `heirloom_base.efficiency` (default 1.0) and `max` the field. Android JSON
  therefore imports unchanged; the legacy fields are not written back. The combat stat fields (`attack_bonus`, ...) stay plain
  fields; `combat_stat` modifiers add on top of them.

  **Validator rules (V20, implemented; reject unless marked warn):** duplicate `(kind, skill/stat scope, op)` within one item;
  unknown `kind` or unknown skill key; an heirloom modifier with only one of `base`/`max`; a `value` outside the kind's allowed
  range (`KindSpec::value_range`; negatives are legal where the range allows them); `op` missing on a kind without a default;
  `stat` missing on `combat_stat` or present on another kind; `skill` on `combat_stat`; both `value` and `base`/`max`; a legacy
  field and an equivalent explicit entry on the same item (a duplicate by construction); a heirloom efficiency tool without
  exactly one base/max `tool_efficiency` entry (V08 of the heirloom proposal).

- **Engine integration:** the engine builds a `ModifierStack` per planning or settlement operation from state (a function per
  source, `fn prestige_modifiers(&PrestigeBoosts, &PrestigeProgress) -> impl Iterator<Item = Modifier>`, `gear_modifiers` for
  the equipped items, set modifiers from the design document, etc.) and calls `resolve`; expiry of timed sources (2x boost,
  blessing) is decided while building the stack with the engine's `now` from the `Clock` port, so `resolve` is clock-free and
  pure. Events: none of its own; expiring sources emit `BuffExpired` (outside this unit) and schedule `next_wakeup()`. Views:
  `ModifierBreakdown` for the Bonuses screen and the preview of a session ("XP x3.75 = 2 x 1.5 x 1.25"); the trace names the
  item or the set and threshold of every gear term. State touched: none. Wiring is Phase 3.
- **Content:** `equipment.json` gets `modifiers` and `tags` (this proposal, the design document and
  `combat/heirloom-stats.md`); `KindSpec` is a code table (bounds like 0.5, 0.6 are rules today hard-coded in Kotlin); see
  Alternatives for moving it to content. Content stores **keys only**: `modifier_kind_<name>` (and `modifier_source_<name>`)
  are the stable text keys from which clients build labels.
- **Determinism & time:** no RNG, no clock inside `resolve`. Arithmetic order is fixed by `ModifierSource::rank()` and a stable
  tie key (item key, set key and threshold) within a source, not by the order of `push`: two stacks with the same terms in a
  different insertion order give the **bit-identical** result. The stack composes in `f64`; the helpers that need Android's
  `Float` chains (`modifiers::heirloom`, `modifiers::tool`) keep `f32` internally and cross into the stack as `f64` values
  (`f32 as f64`), and a consumer that needs `f32` converts the resolved value back at its own boundary. Every kind's final
  result is **rounded to 9 decimals before clamping**, so `x0.8` and `x1.25` cancel to exactly `1.0` and the last-bit order
  effects of different rank orders vanish.
- **Text:** none in the SDK. `ModifierKind` and `ModifierSource` are stable enums; the client maps them to a localised label
  through the keys `modifier_kind_<name>` / `modifier_source_<name>`.
- **Persistence:** none. The stack is derived on demand and never saved.
- **Deviations (this unit is `reinterpreted`):**
  1. **One composition function** instead of ~30 independent formulas. Reason: single tested order and clamps; the
     Bonuses screen and the simulation can no longer disagree.
  2. **Order by source rank** rather than by call order. Reason: determinism independent of how the engine collects sources;
     the rank follows Android's actual order where one exists (`boost * blessing * prestige`, `BoostRepository.kt:45-47`).
     Only that order plus `Gear` is fixed in Phase 1 (decided): boost, blessing, prestige, gear. `Gear` ranks after
     `Prestige` (decided 2026-12-06); the rank only decides trace order and ties because add terms are summed before mul
     terms.
  3. **Context rules in one place.** Ironman (purchased terms inert) and Elder Isle (flag per term) are applied by `resolve`,
     not repeated per call site (`BoostRepository.kt:45`, `:238-245`, `PlayerRepository.kt:2348`); this also covers the Elder
     Isle and ironman guards around `tool_efficiency` (`skills/tool-efficiency.md`).
  4. **`f64` composition, no per-kind precision** (decided; replaces the first draft's `Precision::F32` column). Android uses
     `Float` for tools, shop, blessings and tower. The stack composes in `f64`, rounds to 9 decimals and the heirloom/tool
     helpers keep `f32` internally. Cost: a stack result converted to `f32` can differ from Android's pure-`Float` chain by one
     ulp, which matters only where a price or count is truncated exactly at an integer (`(price * 0.75f).toInt()`,
     `ShopViewModel.kt:338-339`); the shop consumer converts to `f32` before truncating, and the parity tests compare with a
     one-ulp tolerance plus an exact-boundary case list.
  5. **Add terms sum, Mul terms multiply in sequence, then clamp** (decided): `(base + sum of Add) * product of Mul`. It
     reproduces every known Android case (the shop sell price is `(1 + pct + cape) * prestige`; sum kinds have no muls).
  6. **Timed sources are resolved by the caller with `now`**, not inside `resolve` (Android reads `System.currentTimeMillis()`
     as a default argument).
  7. **Rounding is declared, not applied.** `KindSpec.rounding` tells the consumer (`Trunc` for item counts, `Round` for
     displayed combat stats, Rust `round`, decision 4: the half-up helper is dropped because the two differ only on negative
     ties); Android does this at each call site.
  8. **Gear boosts for every kind** (decided, new vs Android): `modifiers` on any equipment, any `ModifierKind`, global or one
     skill, op `add` or `mul`, per-kind caps still apply. The nine `*_efficiency` fields are folded in at load. Cost: the
     generated Kotlin `EquipmentData` loses nine properties and gains `modifiers` (Call-site changes).
  9. **Time boosts are speed multipliers** (decided): `2.0` = twice as fast, duration = base / speed, one convention for tools
     and `session_duration`. Android's town reduction is a duration factor (`max(1 - sum, 0.5)`, `TownRepository.kt:190-196`);
     the future Town source converts it to one `Mul(1 / (1 - sum))` speed term. Same resulting durations. Android's 0.5
     duration floor (a speed maximum of 2.0) is a clamp on the **Town source only**, not on the `session_duration` kind
     (decided 2026-12-06), so gear and sets can exceed a speed of 2.0. **To check against the Android code when the Town
     source is wired** (`TownRepository.kt:190-196`): that the 0.5 floor applies to the sum of building reductions alone and
     nothing else is multiplied inside it.
  10. **Penalties are legal** (decided): negative values are allowed on every kind; each kind has a floor in `KindSpec`
      (xp/yield >= 0, speed minimum 0.1) and every clamp is marked in the trace (`clamped_here`, `ClampSide`).
  11. **Combat kinds before the simulators** (decided): `damage_dealt`, `damage_taken` and `combat_stat` (a way to target one
      stat, e.g. `strength_bonus`) join the closed `ModifierKind` now; content and the stack accept them in Phase 1, the combat
      simulators read them in roadmap phase 4.
  12. **Prestige percentages compose as `Mul(1 + pct / 100)`** (decided, as Android multiplies a `1 + pct/100` factor with the
      other XP terms, `BoostRepository.kt:41,47`), not as an additive bucket.
- **Alternatives:**
  - **No generic stack**: keep one pure function per kind (as today) in `modifiers/` and share only the types
    (`ModifierContext`, caps). Smallest step and closest to Android, but keeps the order scattered and the breakdown
    hand-written. **Rejected** (generic stack decided).
  - **Unify on `f64`** and accept a one-ulp drift against Android's `Float` paths. **Taken** for the stack (Deviation 4); the
    two helper modules keep `f32`.
  - **Keep per-kind `Precision::F32`** in `KindSpec` (first draft): **rejected** (decided).
  - **Cache resolved values** per `(kind, scope)` and invalidate by a state revision counter; the stack is small
    (<= ~15 terms) so evaluation is microseconds, caching is a later optimisation if profiling asks for it.
  - **Timed modifiers as first-class** (`expires_at` on `Modifier`, the stack filters by `now`): moves expiry out of the
    source builders but puts the clock into `resolve`; rejected for now (Deviation 6).
  - **Data-driven kinds** (`modifier_kinds.json`: base, bounds, rounding) so mods can add kinds: larger scope, only worth it
    if modding of rules is a goal. `ModifierKind` stays a closed enum.
  - **Gear boosts only for the nine tool kinds** (Android's reach): **rejected** (decided; any kind, any equipment).
  - **Prestige as an additive bucket** (`Add(pct/100)`): **rejected** (decided; `Mul`).
- **Parity tests (they define the new behaviour; per-source parity against Android is added by each source proposal):**
  - Order independence: terms `Mul(2.0)` Boost2x, `Mul(1.5)` Blessing, `Mul(1.25)` Prestige resolve `Xp` with base 1.0 to
    `3.75` in all 6 insertion permutations, bit-identical. `Mul(2.0)` and `Mul(2.0)` in sequence give `4.0`.
  - Ironman: the same three terms with Boost2x and Blessing `Origin::Purchased` give `1.25` in an ironman context; a
    `PostPrestigeBoost` `Mul(2.0)` (earned) in addition gives `2.5`; trace shows `skipped: Ironman` for the two purchased
    terms.
  - Elder Isle: terms with `on_elder_isle = false` are skipped; an `Xp` stack with only such terms resolves to the base value.
  - Add then Mul: `SellPrice`, base 1.0, `Add(0.25)` Mercantile, `Add(0.10)` Cape, `Mul(1.2)` Prestige -> `(1 + 0.25 + 0.10) * 1.2`
    in `f64`, rounded to 9 decimals; compare with the Kotlin expression `(1f + 25 / 100f + 0.10f) * 1.2` (`ShopViewModel.kt:331,348`)
    within one `f32` ulp, plus the integer-boundary price cases once wired.
  - Cancellation (decision 13): `Mul(0.8)` and `Mul(1.25)` on `ToolEfficiency` resolve to exactly `1.0` (`==`, not
    approximately), in every insertion order; without the 9-decimal rounding the raw `f64` product is not `1.0`.
  - Bounds: `DeathKeep` base 0.10 with `Add(0.15)` -> `0.25`; with `Add(0.80)` -> `0.60` and `clamped = Some(Max)`; `BuyPrice`
    `Add(-0.25)`, `Add(-0.30)` -> `0.5` clamped; `InputSave` `Add(0.8)` -> `0.5`. Speed kinds: `SessionDuration` `Mul(2.0)` and
    `Mul(1.5)` -> `3.0` (no town cap wired); a gear penalty `Mul(0.05)` -> floored at `0.1` with `clamped_here` set.
  - Penalties (decision 13): `Xp` with `Add(-2.0)` (minus 200 pp) floors at `0.0`, trace marks the clamp; `Xp` `Add(-0.1)` ->
    `0.9`, no clamp; a negative `value` on every kind within its range is accepted by the validator, outside the range rejected.
  - Scope: a `Modifier` with `scope = Skill(mining)` is skipped for `resolve(.., Skill(fishing))` (`SkipReason::OtherScope`) and
    `Global` terms apply to every skill; a `Stat(strength_bonus)` term applies to `resolve(CombatStat, Stat(strength_bonus))` only.
  - Precision: a tool efficiency (`f32`) times a prestige factor (`f64`) resolves in `f64`; converting to `f32` equals Kotlin's
    `Float` product within one ulp (a case chosen where the pure-`f32` chain and the `f64` product differ by one ulp).
  - Empty stack: `resolve(kind, ..., base)` returns `spec.base` (or the given base) unchanged, never NaN.
  - Trace: steps list every term in rank order with the running value; `value_after` of the last step equals `value` before
    clamping; a gear term carries `Provenance::Item`, a set term `Provenance::SetBonus` (design document).
  - Gear content (Phase 1): every non-null `*_efficiency` of the shipped `equipment.json` is folded into a `tool_efficiency`
    modifier of the matching skill with the same value; a file with both a legacy field and the same explicit entry is
    rejected; `gear_modifiers` of a pickaxe returns one `Gear` `Mul` term for mining; a global `xp` `add 5` returns `Add(0.05)`.
  - Source order (decided 2026-12-06): the trace lists Boost2x, PostPrestigeBoost, Blessing, Prestige, Gear in that order for
    any insertion order; a `Gear` term never precedes a `Prestige` term in the trace; an Add-only stack gives the same sum
    wherever Gear sits (the rank decides trace order and ties only).
  - Double count (decided 2026-12-06): for an item with a mining-scoped `tool_efficiency 2.0` and a global `tool_efficiency
    1.5`, `gear_modifiers(.., Some(mining))` returns the global term only; `gear_modifiers(.., Some(fishing))` returns both
    (the mining one is dropped later by scope, `OtherScope`); `gear_modifiers(.., None)` returns both. Planner stack for
    mining with the tier-adjusted `3.0` (tier difference 2, `skills/tool-efficiency.md`) resolves `3.0 x 1.5 = 4.5`.
  - Town floor (to be re-checked when the Town source is wired): the Town term alone is clamped at speed 2.0; a stack with
    Town `2.0` and a gear `Mul(1.25)` resolves `2.5`, not `2.0`.
  - Validator (decision 15): duplicate `(kind, scope, op)`, unknown kind, unknown skill key, an heirloom entry with only
    `base`, and a `value` outside the kind's range are each rejected with the rule id.
  - Cross-source regression (added when each source is wired, from Android functions): `BoostRepository.xpMultiplier` over a
    seeded set of 1,000 `PlayerFlags` (boost on/off, blessing, ironman, prestige tiers) equals the SDK `Xp` stack bit for bit;
    likewise `deathKeepFraction`, `inputSaveFraction`, `mercantileBuyDiscount`, `playerSessionDurationMultiplier` (converted).
  - Android tests to keep running: none exercises the numbers directly; the tests that construct `BoostRepository`
    (`SessionAlarmTest`, `SaveRoundTripTest`, `BacklogFoodReservationTest`, `HouseBillTest`, `OfflineCatchUpMutexTest`, ...)
    only wire it and stay valid. `HeirloomStatsTest` needs the `modifiers` adaptation described under Call-site changes.

## Open questions

- **Coin and yield composition at collect time** (blessing, goose pet, prestige, cape) was not traced: `unverified`. It has to
  be read in `HomeViewModel.kt:1123,1276` and the simulators before the sources are wired. (Still open, decided so.)
- **Cape fields.** `cape_skill` / `cape_bonus` (`EquipmentData.kt:33-34`) are not folded in Phase 1: the cape source is wired
  later with its own rank. Whether they then fold into `xp` gear modifiers scoped to the skill (the cape bonus plus the
  prestige `cape_scaling` rule) is decided with the cape source.
- **Deferred, explicitly open: ranks of Cape, Pet, Sigil, Potion, Town, Flow and Mercantile.** Only boost, blessing, prestige,
  gear is fixed; the other sources get ranks when wired (with the pets, sigils and potions proposals).
- **Deferred, explicitly open: cape fields** (see above) and **coin/yield composition at collect time** (see above).
- **Where timed sources live.** `now` is passed when building the stack; confirm that no `resolve` call needs expiry in the
  middle of a session (a blessing that expires mid-session is applied per whole session in Android? `unverified`).
- **Pets and sigils.** The overview lists pets, sigils and potions as modifier sources; pet boosts are per-session plumbing in
  Android (`TowerViewModel.kt:249-254`, `PetBattle.boostPercent`) and sigils were not traced: they need their own source
  proposals before they appear in the stack.
- **Documents outside `proposals/` that should change:** `docs/sdk/overview.md:36` (point to this proposal) and
  `docs/domains/glossary.md` for the term "modifier"; `docs/proposals/core/content-types.md` (the `EquipmentData` row: `slot` as
  closed `EquipSlot` (the only slot enum), new `tags`, `modifiers`, no `heirloom_slot`, legacy `*_efficiency` folded at load; the new `equipment_sets.json`
  table; validator rules V20 gear modifiers, V21 tags, V22 tower and V23 sets; V17-V19 are the requirement rules); `docs/design/content-and-text.md` (folding of
  legacy fields, keys-only text for modifier kinds, closed `traits` versus open `tags`); `docs/design/engine-api.md` (the
  `ModifierBreakdown` and `SetView` views); `docs/design/bindings.md` (saturating conversion of unsigned values);
  `docs/design/index.toml` (registers the new design document, done); `docs/domains/*/rules.md` get per-kind formulas when
  implemented. The gear model extends ADR 0002's content conventions and is recorded in
  [ADR 0003](../../architecture/decisions/0003-equipment-modifiers-tags-and-sets.md) (written 2026-12-06).

## Decision log

- `2026-12-06` — open: proposal written against Android `acb5e30`. The inventory above was read from the cited lines; the
  coin/yield composition at collection and pet/sigil sources were not traced (`unverified`).
- `2026-12-06` — adapted: authors answered the open questions. (3) Unsigned core types, saturating FFI. (4) No half-up rounding
  helper; `Rounding::Round`. (11) Generic gear boosts: `EquipmentData.modifiers` with `kind`, optional skill scope, explicit
  `op` (defaults: efficiency `mul`, xp/yield/coins `add` in percentage points) and `value`; the nine `*_efficiency` fields fold
  in at load; any kind on any equipment; narrower scopes deferred. (12) Heirloom entries carry `base`/`max`, lerped with one
  factor; combat stat fields stay plain; the tool tier bonus applies only to `tool_efficiency`; time boosts are speed
  multipliers (duration = base / speed). (13) Add terms sum, Mul terms multiply in sequence, then clamp; composition in `f64`
  (heirloom and tool keep `f32` internally); `ModifierSource` ships with the Android-fixed order only (plus `Gear`); negative
  values legal with per-kind floors; clamps marked in the trace; 9-decimal rounding before clamping; combat kinds
  (`damage_dealt`, `damage_taken`, `combat_stat` with a stat target) join the closed enum now, wired in Phase 2; penalties
  authorable on the piece or a low set row (the set validator warning lives in the design document). (14) Content stores keys
  only; clients build `modifier_kind_<name>` labels; Phase 1 scope for gear is content shape, folding, validator rules and a
  pure `gear_modifiers`, no engine wiring (Phase 3); coin/yield composition stays open. (6) Prestige percentages compose as
  `Mul(1 + pct/100)`. (15) Gear validator rules. (16-21) Equipment sets are specified in
  `docs/design/equipment-modifiers-and-sets.md` (original feature, no proposal required). Closed by these decisions: rank order
  beyond Android's, precision per kind, prestige `Mul` versus `Add`, per-skill scope (the `ModifierScope` enum). New open
  questions: Gear rank, the town duration floor, the tool slot double count.
- `2026-12-06` — adapted (decision value unchanged): authors answered the three questions and revised the heirloom slot.
  (6) Source order is boost, blessing, prestige, gear; Gear ranks after Prestige and the rank only decides trace order and
  ties (add terms are summed before mul terms); the provisional rank 100 and its question are removed. (7) Android's town
  duration floor 0.5 (speed maximum 2.0) is a clamp on the Town source only, not on the `session_duration` kind, so gear and
  sets can exceed 2.0; to be checked against the Android code when the Town source is wired. (3) The `tool_efficiency` kind
  is scope-driven (skill or global); the tier bonus applies only to skill-scoped entries using the item's own
  `requirements[skill]`; double count closed: for working skill S the planner takes the tier-adjusted skill-scoped values
  and `gear_modifiers(equipped, Some(S))` omits exactly those entries, everything else (global included) enters unchanged.
  (1) `heirloom_slot` and `EquippedSlot` are gone from `EquipmentData` and the `gear_modifiers` signature; only `EquipSlot`
  remains. (10) Ranks for pets/sigils/potions, cape fields and coin/yield composition stay deferred. ADR 0003 written.
- `2026-12-06` — implemented in `if-core::modifiers` (kind specs, sources, `ModifierStack`, `resolve` with its trace): add terms sum, mul terms multiply in sequence, the result is rounded to 9 decimals and clamped; terms are ordered by (source rank, provenance, op, value), so the result is bit-identical for any insertion order. Floors of 0 on the percent kinds that Android leaves unbounded are ours (they only bite on penalties); `BonusRoll` and `BlessingDuration` specs are provisional. Still to write: `gear_modifiers`, `set_modifiers` and the sources (decision stays `adapted`).
- `2026-12-06` — implemented `modifiers::gear_modifiers(equipped, working_skill)`: one `Gear` term per entry with `Provenance::Item`, percent-kind `add` converted from percentage points, kind default op applied, the working skill's own `tool_efficiency` left out (global one kept). Takes `(key, &EquipmentData)` pairs with `&str` skill (no slot). An unresolved `base`/`max` pair counts at `base`; an entry with no op is skipped (validator rejects it). `gear_term` is shared with the set bonuses. Still to write: `set_modifiers`, `set_views`, heirloom resolve and `modifiers::tool` (decision stays `adapted`).
- `2026-12-06` — implemented `modifiers::sets`: `SetIndex` (item and tag lookups and threshold rows converted to terms, built once per content), `SetCache` (memo of evaluations keyed by the equipped items per position and each relevant set's `requires` outcome, bounded at 32 loadouts, hit/miss stats), uncached `set_modifiers` and `set_views`, `SetView`. `requires` is re-asked on every call because player state cannot be fingerprinted; irrelevant gear asks nothing. Terms are `Gear` with `SetBonus { set, pieces }`.
- `2026-12-08` — direction changed by the pre-Phase 3 grilling (decision value unchanged): `Origin { Earned, Purchased }` and the
  per-term `on_elder_isle` are to be removed. Which terms apply in a situation is decided by the player's active spheres (game modes such
  as Ironman, realms such as the Elder Isle, events), whose policy rules block or allow the action `apply_modifier` by source and tag;
  the rules are compiled into a per-term bitmask, and `SkipReason` becomes `Sphere(SphereId) | OtherScope` (first match). `ModifierContext`
  becomes the active set. Timed sources (2x boost, post-prestige boosts, blessings) become effects in the active set. Design to come in
  `core/spheres-and-effects`; terms in the [glossary](../../domains/glossary.md).
- `2026-12-19` — adapted (decision value unchanged): the authored value range depends only on the operation, never on the kind
  (`Add` -1000..=1000, `Mul` 0.001..=100). `ModifierKind::value_range(op)` moves to `ModifierOp::value_range()`; the per-kind
  `KindSpec::value_range` sketched above is not built. Decided in the SDK simplification grilling; the move lands with the
  `simplify/shared-helpers` cleanup (the one public API removal that cleanup allows).
- `2026-12-19` — renumbered (decision value unchanged): the combat simulators that read `DamageDealt`, `DamageTaken` and
  `CombatStat` are roadmap phase 4; the body's "Phase 2" used the earlier SDK numbering and now says roadmap phase 4.
