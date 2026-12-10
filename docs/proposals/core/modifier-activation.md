# Proposal: Modifier activation stages, milestone stacking, curves, variables and the modifier registry

- **Decision:** open
- **Fidelity:** reinterpreted (no Android original; the mechanism is an SDK design that generalises the "equipped item gives a
  modifier" rule of ADR 0003)
- **Reference:** IdleFantasy-android @ `acb5e303` (cited only to show what Android lacks)

## Origin

- **Source:** none in Android. This proposal is **not modelled on Android code**. Android has no item that gives a bonus while it is
  merely carried, and no item whose bonus grows with the number of copies or with a threshold:
  - Potions are consumed when chosen, not carried: `app/src/main/kotlin/com/fantasyidler/ui/viewmodel/CombatViewModel.kt:759-760`
    (`playerRepo.consumeItems(mapOf(potionKey to 1))`; the same at `:941`). The caller cites line 759; the checked-out file shows the
    call on `:760`, so the exact line at `acb5e303` is `unverified`.
  - Pets are entities with their own state, not modifier-carrying items (`docs/proposals/core/modifiers.md`, Pet source, rank 35).
  - Heirloom stats count only for equipped items (`app/src/main/kotlin/com/fantasyidler/simulator/HeirloomStats.kt`; see
    `docs/proposals/combat/heirloom-stats.md`).
  - Gear boosts exist only as the nine `*_efficiency` fields and the cape fields of `EquipmentData`
    (`app/src/main/kotlin/com/fantasyidler/data/json/EquipmentData.kt:24-34`), always read from the equipped set.
- **Kind:** original SDK feature (content schema + `if-core` modifier machinery).
- **Purpose:** let content authors (the base game and mods) write an item whose modifier is active while the item is merely owned
  ("charm"), or active everywhere from the moment the content loads (a global modifier), optionally growing with milestones
  (thresholds, or one stack per N copies), with every term explainable on the Bonuses screen. This is a mechanism only.
- **Behaviour (Android):** n/a - no counterpart.
- **Inputs / data (Android):** n/a.
- **State & side effects (Android):** n/a.
- **Callers (Android):** n/a.
- **Platform coupling (Android):** n/a.

### SDK starting point (what exists today)

- `crates/if-core/src/modifiers/gear.rs`: `gear_modifiers(equipped, working_skill)` takes **equipped items only** and emits one
  `ModifierSource::Gear` term per entry of `EquipmentData.modifiers` (`gear.rs:54-74`). `gear_term` (`:21-44`) converts units
  (percentage points to fractions for `add` on percent kinds), sets `Origin::Earned`, `on_elder_isle: true` and
  `Provenance::Item(key)`. A `ModifierValue::Scaled { base, max }` that was not resolved against an item level **counts at `base`**
  (`authored_value`, `:10-14`).
- `crates/if-core/src/modifiers/stack.rs`: `ModifierSource` ranks `Boost2x` 10, `PostPrestigeBoost` 20, `Blessing` 30, `Pet` 35,
  `Prestige` 40, `Gear` 50 (`:14-35`; `#[non_exhaustive]`). `Modifier { kind, source, scope, op, origin, on_elder_isle, provenance }`
  (`:85-95`), `Origin::{Earned, Purchased}` (`:60-65`), `Provenance::{None, Item, SetBonus}` (`:76-83`), `ModifierStack::push`
  (sorted insert, `:173-178`), `resolve` (adds summed, then muls in sequence, rounded to 9 decimals, clamped; `:189-230`) and a
  `trace` of `TraceStep` with `SkipReason::{Ironman, ElderIsle, OtherScope}`. The stack has no removal operation today.
- `crates/if-core/src/modifiers/sets.rs`: `SetCache` is a bounded memo of 32 loadouts keyed by the equipped items and the outcome of
  each set's `requires` (`CACHE_LIMIT = 32`, `:269-279`); set rows stack `cumulative` (every reached row) or `highest` (the last).
- `crates/if-content/src/requirement.rs`: the Requirement language of ADR 0002, one-key JSON nodes (`and`/bare array, `or`, `not`,
  `nand`, `nor`, `xor`, `at_least`, `at_most`) over leaves `skill_level`, `total_level`, `combat_level`, `guild_level`, `flag`, `entry`,
  `badges` (`:24-70`); evaluated against the `RequirementState` trait (`:79-87`).
- `crates/if-content/src/schema/modifiers.rs:104-123` (`GearModifier { kind, skill, stat, op, value }`, `ModifierValue::{Fixed,
  Scaled}`) and `schema/combat.rs:300` (`EquipmentData`, the only content model with a `modifiers` list today).
- `docs/architecture/decisions/0003-equipment-modifiers-tags-and-sets.md` (generic gear modifiers, composition, sets) and
  `docs/proposals/core/modifiers.md` (the stack, kinds, sources, trace).

## Proposal

- **Target:** `if-content` (`schema/modifiers.rs`: `Activation`, `Milestones`; new tables `variables.json` and `curves.json`;
  `requirement.rs`: two new leaves in a milestone predicate; validator rules V42-V54) and `if-core` (`modifiers`: new
  `ModifierSource::Owned` and `Exists`, `modifiers/registry.rs` with the aggregated registry, stage computation, milestone and curve
  evaluation). Engine commands, events and views belong to Phase 5.

### Decided design (2026-12-07)

All items were accepted by the authors on 2026-12-07; they are the proposal, not questions.

- **M1 Stages by name.** Each entry of an item's `modifiers` list gets an `activation` field. Content writes stage **names**; the
  numbers are internal weights used only for comparison and can be re-weighted without touching content. The stage list is a closed
  enum in code: `inactive` (weight 0), `exists`, `owned`, `equipped`. `inactive` is the null/init value: it never applies and is a
  failsafe against bugs. "In use" was considered and dropped.
- **M2 Comparison.** An item's current stage is computed by the engine. An entry is active when `item_stage >= entry.activation`
  (so equipped implies owned implies exists). An entry whose activation is `inactive` never applies (an explicit rule, because every
  item stage would otherwise satisfy weight 0).
- **M3 Default.** An **omitted** `activation` means `equipped`, today's behaviour. The field is omitted from JSON when it is the
  default, so all shipped content is unchanged. `exists` (active once the content loads, a global modifier) must always be written
  explicitly, and the validator warns on it so global modifiers can never appear silently. An explicit `inactive` switches an entry off.
- **M4 Source per stage.** `equipped` -> `ModifierSource::Gear` (rank 50, trace unchanged); `owned` -> new `ModifierSource::Owned`
  (rank 55); `exists` -> new `ModifierSource::Exists` (rank 60). Ranks are provisional. Terms below `equipped` are `Origin::Earned`
  (active for ironmen) and active on the Elder Isle by default (`on_elder_isle: true`).
- **M5 Restrictions.** `combat_stat` and `tool_efficiency` kinds must stay `equipped` (validator error otherwise). Set rows may only
  use `equipped`. A `Scaled` (heirloom) value resolves against item level only when equipped; below `equipped` it counts at `base`,
  as `gear_term` does for unresolved values.
- **M6 Sigils.** A sigil is active while its host is active (`docs/proposals/core/sockets-and-sigils.md`, D16); sigil terms stay a
  separate source (`ModifierSource::Sigil`, rank 45) and are not changed by this proposal.
- **M7 Stacking.** By default **no stacking**: one term per item key however many copies. Opt-in through `milestones`: an object with
  `rows`, a `stack_max` and a `curve`. Row forms (exactly one per row): a **threshold** row `{ "when": <predicate> }` gives 1 stack
  when met; a **repeating** row `{ "per": { "measure": "inventory_copies", "entity": "self", "every": 50 } }` gives
  `floor(copies / every)` stacks.
- **M8 Predicates.** Milestone predicates reuse the Requirement language and add two leaves: `has_in_inventory { entity, amount }`
  and `max_health { target, value }`. Entity references are a closed set: `self` (the item carrying the modifier) and `player` (also
  written `player.self`). Trigger values are written **inline**: a literal number or `{ "var": "name" }`. Every leaf declares the
  state it depends on (the inventory of a key, a stat) for the cache.
- **M9 Limits.** `stack_max` is a limiter: **required** on any entry with a repeating row; counts above it clamp (never an error).
  The validator also enforces a content-wide hard ceiling, the global variable `max_stacks`, so a mod cannot write 10^9. Curve
  evaluation is closed form (O(1)) or a binary search for table forms (O(log k)) and **never loops over stacks**.
- **M10 Curves.** A new table `curves.json`; each curve is an object with its own id and a required author-facing `doc`; a milestone entry points
  at a curve by id. A curve maps stacks `n` to a scale `s`: for `add` entries `total = value * s`; for `mul` entries
  `factor = 1 + (value - 1) * s`; with no curve `s = n` (linear). Allowed forms use only `+ - * /`: `linear`, `table` (step or
  piecewise-linear points), `diminishing` `n / (n + k)` and, added 2026-12-10 for the chaos intervention curve of `core/entropy`,
  `quadratic { coefficient }` (`s = coefficient * n * n`). No `exp`/`ln`/`pow` (their last digits differ between platforms and
  would desync saves and replays).
- **M11 Variables.** A new table `variables.json` of named numbers with a required author-facing `doc` each. Mods can override through content
  layers. Resolved at **load** (zero runtime cost). Referenced as `{ "var": "name" }` in numeric fields of milestones, curves and
  modifier values (and, decided 2026-12-10, in any numeric content field that the content reference marks as referable, such as warp
  costs). **No expressions**; a variable **may refer to another variable** (`{ "var": "other" }` as its value, decided 2026-12-10), chains
  are resolved at load and a cycle is an error (V49). IDs are not variables: they stay plain strings typed by their field (ADR 0006); a
  field that can name entries of several kinds writes `table:key`. Live game state (max health, copies owned) is **not**
  a variable but a named predicate/measure from the closed vocabulary.
- **M12 Registry and cache.** All modifiers are aggregated into one structure. Each term keeps an origin pointer (table, key, entry
  index), its activation stage, the milestone stacks reached and an optional `desc_key` (a localization key, never a string; if
  absent the client builds the line from kind, value and the origin item's display name). The cache uses per-source dirty flags plus
  a version counter; resolved values are memoised per (kind, scope, context) against the version.
- **M13 Scope.** Mechanism only. No shipped item uses `owned` or `exists`; no code in the Phase 2 branch; which items become charms
  is a separate content design question. The Bonuses screen shows the origin and description of every term. Order of work:
  content reference tooling, then variables/curves/modifier activation (this proposal), then sockets and sigils, then currencies and
  shops.

### Shape

```rust
// if-content: schema/modifiers.rs
/// Closed list of stages. `Default` is `Inactive` (the init value that never applies); the JSON default of the FIELD is `Equipped`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Activation { #[default] Inactive, Exists, Owned, Equipped }
impl Activation {
    /// Internal comparison weight (0, 1, 2, 3 today); never serialised. Re-weighting touches only this function.
    pub const fn weight(self) -> u8;
}

// GearModifier gains two optional fields (serde: omitted when default / None):
//   #[serde(default = "Activation::equipped", skip_serializing_if = "Activation::is_equipped")] pub activation: Activation,
//   #[serde(default, skip_serializing_if = "Option::is_none")] pub milestones: Option<Milestones>,
//   #[serde(default, skip_serializing_if = "Option::is_none")] pub desc_key: Option<Key>,

/// A number written in content: a literal or a reference to `variables.json`. Resolved at load into f64.
pub enum Num { Lit(f64), Var(Key) }

pub struct Milestones {
    pub rows: Vec<MilestoneRow>,                 // non-empty
    pub stack_max: Option<u32>,                  // REQUIRED when any row is repeating (V47)
    pub curve: Option<Key>,                      // key into curves.json; None = linear (s = n)
}
pub enum MilestoneRow {
    Threshold { when: Predicate },               // 1 stack when met
    Repeating { per: PerSpec },                  // floor(measure / every) stacks
}
pub struct PerSpec { pub measure: Measure, pub entity: EntityRef, pub every: Num }
pub enum Measure { InventoryCopies }             // closed; grows by proposal
pub enum EntityRef { Item /* "self" */, Player /* "player" | "player.self" */ }

/// The Requirement language plus two leaves. Keeping this a separate type leaves the gate semantics of ADR 0002 untouched.
pub enum Predicate {
    Requirement(Requirement),                    // all existing leaves and operators
    HasInInventory { entity: EntityRef, amount: Num },   // the entity's key held >= amount
    MaxHealth { target: EntityRef, value: Num },         // max health >= value
    And(Vec<Predicate>), Or(Vec<Predicate>), Not(Box<Predicate>),   // operators over predicates
}

/// The state a leaf reads, declared per leaf; the registry unions these to know what invalidates a term.
pub enum Dep { InventoryKey(ItemId), Stat(StatKey), Flag(Key), Level(SkillSel) }
impl Predicate { pub fn deps(&self, owner: &ItemId) -> Vec<Dep>; }

// if-content: tables
pub struct VariableData { pub value: f64, pub doc: String /* author-facing English, never shown to players */ }  // variables.json, flat
pub struct CurveData { pub doc: String, pub curve: CurveForm }                              // curves.json, key = curve id
pub enum CurveForm {
    Linear { slope: Num },                                                     // s = slope * n
    Table { mode: TableMode, points: Vec<(u32, Num)> },                        // strictly increasing n
    Diminishing { k: Num },                                                    // s = n / (n + k), k > 0
}
pub enum TableMode { Step, Piecewise }

// if-core: modifiers/stack.rs
pub enum ModifierSource { /* existing */ Gear /* 50 */, Owned /* 55 */, Exists /* 60 */ }

// if-core: modifiers/registry.rs
pub struct TermOrigin { pub table: Table, pub key: Key, pub entry: u16 }
pub struct RegisteredTerm {
    pub modifier: Modifier,
    pub origin: TermOrigin,
    pub stage: Activation,                       // the entry's activation (not the item's current stage)
    pub stacks: Option<u32>,                     // Some(n) for milestone entries
    pub desc_key: Option<Key>,
    deps: Vec<Dep>,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum DirtySource { Equipment, Inventory, Stat, Blessing, Prestige, Sigil, Flags }

pub struct ModifierRegistry { /* terms by source, version: u64, dirty: DirtySet, memo: BTreeMap<MemoKey, (u64, Resolved)> */ }
impl ModifierRegistry {
    pub fn new(content: &Content) -> Self;                    // builds Exists terms once
    pub fn mark_dirty(&mut self, source: DirtySource);
    pub fn refresh(&mut self, state: &GameState, content: &Content);   // rebuilds only dirty sources, bumps version if anything changed
    pub fn version(&self) -> u64;
    pub fn resolve(&mut self, kind: ModifierKind, scope: &ModifierScope, base: Option<f64>, ctx: &ModifierContext) -> &Resolved;
    pub fn terms(&self, kind: ModifierKind) -> impl Iterator<Item = &RegisteredTerm>;   // Bonuses screen
}

// pure, closed form
pub fn item_stage(state: &GameState, item: &ItemId) -> Activation;           // Equipped | Owned | Exists
pub fn entry_active(item_stage: Activation, entry: Activation) -> bool;     // entry != Inactive && stage.weight() >= entry.weight()
pub fn stacks(m: &Milestones, eval: &impl PredicateState, owner: &ItemId, vars: &Variables) -> u32;   // clamped to stack_max and max_stacks
pub fn curve_scale(curve: Option<&CurveData>, n: u32) -> f64;               // O(1) or O(log k); no loop over n
```

### Behaviour

1. **Item stage.** `item_stage` is `Equipped` when the key is in an equipped slot, `Owned` when the inventory count is at least 1,
   else `Exists`. Whether an equipped item stays in the inventory map is decided in `state-model.md` (`unverified`); `item_stage`
   must treat an equipped item as owned either way (equipped implies owned).
2. **Active entry.** `entry_active(stage, activation)` is false for `Inactive`, else `stage.weight() >= activation.weight()`.
3. **Term build per entry.** For each active entry: without `milestones` one term (value as `gear_term`, plus the source of the
   entry's stage, `Origin::Earned`, `on_elder_isle: true`, `Provenance::Item(key)`), however many copies. With `milestones`:
   `n = min(sum of rows, stack_max, max_stacks)` where a threshold row gives 1 when its predicate holds and a repeating row gives
   `floor(copies / every)` (integer arithmetic; `every` is resolved to a positive integer at load); if `n == 0` no term is emitted;
   else `s = curve_scale(curve, n)` and `add` gives `Add(value * s)` (percent kinds `/ 100` as in `gear_term`), `mul` gives
   `Mul(1 + (value - 1) * s)`. Without a curve `s = n as f64`.
4. **Curves.** `linear`: `s = slope * n`. `table`/`step`: `s` of the last point with `n_i <= n`, 0 before the first point. `table`/
   `piecewise`: between points `s = s0 + (s1 - s0) * (n - n0) / (n1 - n0)`, from an implicit `(0, 0)` before the first point,
   held at the last point beyond it. Lookup is a binary search (`partition_point`). `diminishing`: `s = n / (n + k)`. `quadratic`: `s = coefficient * n * n`. Only IEEE
   `+ - * /` on `f64` (no fused operations, no libm calls), so every platform gives the same bits.
5. **Variables.** Resolved when content (all layers) is merged: every `{ "var": ... }` is replaced by the number. A variable whose
   value is another `{ "var": ... }` is followed to a number (depth-first, visited set); a cycle or a value that ends in a non-number is an
   error. The shipped table contains at least `max_stacks`.
6. **Source and trace.** The stage selects the source (M4). `Provenance::Item(key)` is kept; the trace step gains the `TermOrigin`,
   `stacks` and `desc_key` through `RegisteredTerm`, so the Bonuses screen can show "Lucky Charm (entry 0), 3 stacks, owned".
   Rank only orders the trace and the sequence of `mul` terms; `add` terms sum regardless of rank.
7. **Cache.** The registry holds terms grouped by `DirtySource`. `mark_dirty` is called by the engine when state changes:
   equipment change -> `Equipment` (the `Gear` terms); an inventory change **only when a changed key is watched** (an entry with
   stage `owned`, or a milestone leaf depending on that key, or the item's own `Dep::InventoryKey`) -> `Inventory`; max health
   change -> `Stat`; blessing start or expiry (found through `next_wakeup()`) -> `Blessing`; prestige change -> `Prestige`; sigil
   embed or remove -> `Sigil`; ironman or Elder Isle flag -> `Flags`. `refresh` rebuilds **only the dirty sources' terms**, compares
   them with the old ones and bumps the `version` only when a term changed, so a milestone-neutral inventory change (copies 12 ->
   13 with `every = 50`) costs one comparison and no memo flush. `resolve` memoises per (kind, scope, context) against the version; a
   memo entry whose version differs is recomputed. `Exists` terms are built at load and again only when content reloads.
8. **Stack changes.** `ModifierStack` gains `remove_source(source)` (or the registry owns one stack per source and merges at
   resolve); a sketch only, the choice is an implementation detail with the same results.

#### Alternatives weighed for the cache

- **Full rebuild on every change.** Simplest and obviously correct; every inventory change (hundreds per minute during a collect)
  would rebuild all terms and flush the memo. Rejected on the stability and performance principle of `sdk/AGENTS.md`.
- **A fine-grained dependency graph** (each term re-evaluated only when a state value it reads changes). Cheapest at runtime but
  the most machinery and the hardest to test. Not chosen now; the per-leaf `deps()` declarations (M8) are exactly the edges such a
  graph would need, so it can replace the per-source flags later without a content change.
- **Chosen:** per-source dirty flags plus a version counter (simple, predictable, per-source granularity).

### Engine integration

- **Commands:** none. Activation and stacks are derived from state; the existing commands (equip, collect, buy, sell, craft) call
  `mark_dirty` through the state mutators.
- **Events:** none required. A client that wants a notice when a threshold is reached can diff `registry.version()`; whether an
  `Event::ModifierChanged` is wanted is an open question.
- **Views:** the existing Bonuses breakdown (`docs/proposals/core/modifiers.md`) gains per step: `origin: TermOrigin`,
  `stage: Activation`, `stacks: Option<u32>`, `desc_key: Option<Key>`. A view of a milestone entry shows the next threshold
  (derived from the rows), left to Phase 5.
- **State touched:** none stored. `ModifierRegistry` is derived data and is rebuilt on load.

### Content

- New tables `variables.json` and `curves.json` (base layer), merged by the layer rules of `docs/proposals/core/content-types.md`.
  `equipment.json` entries may carry `activation`, `milestones`, `desc_key`. The shipped content is unchanged: no row writes them.
- Charm items must be rows of a model that has `modifiers` (today only `EquipmentData`, `schema/combat.rs:300`), which needs a `slot`.
  How a non-wearable charm is modelled (a `charm` slot that cannot be equipped, or `modifiers` on `items.json` rows) is an open
  question.

```jsonc
// variables.json
{ "max_stacks": { "value": 100, "doc": "Hard ceiling for the stacks of any milestone entry; stack_max may not exceed it." },
  "lucky_charm_every": { "value": 50, "doc": "Copies of the lucky charm needed per stack." } }

// curves.json
{ "soft_cap":  { "doc": "Diminishing returns: the first stacks count most (n / (n + 20)).", "curve": { "diminishing": { "k": 20 } } },
  "tiers":     { "doc": "Step curve: 1 at 1 stack, 2 at 5 stacks, 4 at 20 stacks.",        "curve": { "table": { "mode": "step",
                    "points": [[1, 1], [5, 2], [20, 4]] } } } }

// equipment.json - an owned charm with a threshold row: +10% XP in mining while owned, one stack once max health >= 100
"miners_charm": { /* ...usual EquipmentData fields... */
  "modifiers": [ { "kind": "xp", "skill": "mining", "value": 10, "activation": "owned",
                   "milestones": { "rows": [ { "when": { "max_health": { "target": "player", "value": 100 } } } ],
                                   "stack_max": 1 },
                   "desc_key": "modifier.miners_charm.xp" } ] }

// a repeating row with a curve: +2% coins per curve unit, one stack per 50 copies, scaled by a diminishing curve
"coin_token": { /* ... */
  "modifiers": [ { "kind": "coins", "value": 2, "activation": "owned",
                   "milestones": { "rows": [ { "per": { "measure": "inventory_copies", "entity": "self",
                                                         "every": { "var": "lucky_charm_every" } } } ],
                                   "stack_max": 40, "curve": "soft_cap" } } ] }

// an explicit exists: a global modifier, active as soon as the content loads (the validator warns, V42)
"world_blessing": { /* ... */
  "modifiers": [ { "kind": "xp", "value": 1, "activation": "exists" } ] }

// default: omitted activation means equipped; this entry is byte-identical to today's content
{ "kind": "xp", "skill": "mining", "value": 5 }
```

#### Validator rules

Ids continue after V26-V35 (`core/currencies.md`) and V36-V41 (`core/sockets-and-sigils.md`); V24-V25 belong to
`combat/light-armour.md`. If a proposal ahead of this one is not accepted first, shift these.

| Id | Severity | Rule |
|---|---|---|
| V42 | warning | An entry writes `activation: "exists"` (a global modifier is never silent). |
| V43 | error | A `combat_stat` or `tool_efficiency` entry has an activation other than `equipped` (an explicit `inactive` is allowed). |
| V44 | error | A set row (`EquipmentSetData` bonus) uses an activation other than `equipped`. |
| V45 | error | A milestone row has both or neither of `when` and `per`; `rows` is empty; `curve` names no entry of `curves.json`. |
| V46 | error | `milestones` on an entry with activation `inactive` (dead content), or a `milestones.curve` on an entry without rows. |
| V47 | error | A repeating row without `stack_max` on its entry; `stack_max` is 0; `stack_max` exceeds the global `max_stacks`. |
| V48 | error | `per.every` is not a positive integer after variable resolution; `measure` is not in the closed list; an entity is not `self` or `player` / `player.self`. |
| V49 | error | A `{ "var": ... }` names no variable; a variable is not a finite number; variables refer to each other in a cycle, or a chain ends in a value that is not a number; `variables.json` lacks `max_stacks` or it is not a positive integer. |
| V50 | error | A `has_in_inventory` / `max_health` leaf has a zero `amount`, a non-finite value, or an item key that is not in the item universe (the `self` entity needs no key). |
| V51 | error | Curve form errors: `table` with no points, with non-increasing `n`, or a non-finite `s`; `diminishing` with `k <= 0`; `linear` with a non-finite slope; an unknown form (no `exp`/`ln`/`pow` form exists). |
| V52 | error | A `mul` milestone entry whose factor `1 + (value - 1) * s` is not positive for `s` at `stack_max` (a table is checked at its points and at `stack_max`); an `add` entry whose total is not finite. |
| V53 | error | A `variables.json` or `curves.json` entry has no `doc` (author-facing English; the player-facing `desc_key` is separate). |
| V54 | warning | A `desc_key` is not a valid text key shape or is missing from the English table; an `owned` or `exists` entry on an item with `Scaled` values (they count at `base`, M5). |

### Determinism & time

- No clock, no randomness. Stage, stacks and curves are pure functions of state and content. All arithmetic is IEEE `f64`
  `+ - * /`, so the results are bit-identical across platforms (M10); no transcendental function is used.
- Blessing expiry reaches the registry through `next_wakeup()`: the engine wakes at the expiry timestamp, marks `Blessing` dirty and
  refreshes. Nothing polls.

### Text

- `desc_key`: a localization key per entry (`modifier.<item>.<n>`), never a string. When absent the client builds the line from the
  kind, value and the origin item's display name. Variables and curves carry an author-facing `doc` (plain English, never a text
  key, never shown to players; decided 2026-12-07), not a `desc_key`. Stage names for the Bonuses screen: `modifier_stage_<name>` (client resources).

### Persistence

- None. Terms, stages, stacks and the memo are derived and never saved. No snapshot version bump. No Android import impact (no
  Android data exists for this).

### Deviations

n/a - there is no Android behaviour to deviate from. Behaviour differences against the **current SDK**: none for shipped content
(omitted `activation` is `equipped`). Two additions to the current SDK that a reader may not expect:
1. `ModifierStack` gains a removal operation (or per-source stacks), which it does not have today.
2. `Requirement` is not extended; milestones use a wrapping `Predicate` so ADR 0002 gates keep their meaning (see Alternatives).

### Alternatives

- **Extend `Requirement` itself with the two leaves.** One language for gates and milestones, and quests or shops could then
  require copies or max health. It also makes `RequirementState` carry inventory and stat reads everywhere. Not chosen; the authors
  may prefer it (open question).
- **Numeric stage in content** (`activation: 2`). Rejected by M1: re-weighting would touch content.
- **Stage "in use"** (an item that is active while a skill session uses it). Considered and dropped (M1).
- **Stacking by default** (per copy). Rejected by M7: unbounded and surprising; stacking is always opt-in.
- **Expression language for variables** (`"every": "level / 2"`). Rejected by M11: flat variables, no evaluator, load-time
  resolution.
- **`exp`/`pow` curves.** Rejected by M10 (platform-dependent last digits).
- **Cache by full rebuild or dependency graph:** see "Alternatives weighed for the cache".

### Replaces (adoption)

- **Adoption step.** Step 3 ("collect/settlement and modifiers", `docs/sdk/bindings.md`, Android adoption path). There is **nothing
  to replace in Android**: no Kotlin code exists for it. It rides on the modifier stack of `core/modifiers.md` (step 3) and the
  content step (step 2) for `equipment.json` fields, `variables.json` and `curves.json`. Needs before it: the modifier stack wired
  into settlement, the state sub-structures (inventory, equipped set, max health).
- **Removed from Android:** nothing.
- **Stays in Android:** everything. The Bonuses tab composables (`BonusesTab.kt`) render the breakdown; they gain the origin,
  stage, stacks and `desc_key` of each term. Notification of blessing expiry stays with `BuffNotificationScheduler`, driven by
  `next_wakeup()`.
- **Kotlin-facing surface** (UniFFI sketch, extends the breakdown of `core/modifiers.md`):

```kotlin
// package uniffi.if_ffi
enum class Activation { INACTIVE, EXISTS, OWNED, EQUIPPED }
data class TermOrigin(val table: String, val key: String, val entry: UShort)
data class ModifierStep(/* existing fields */
                        val origin: TermOrigin?, val stage: Activation?, val stacks: UInt?, val descKey: String?)
// ModifierSource gains OWNED and EXISTS
```

- **Call-site changes:** none in Android code that exists today. A future Bonuses screen reads the new step fields from the
  existing coarse breakdown query.
- **Behaviour change for players:** none. No shipped item uses the new stages.
- **Data migration:** none. No Room data, no save field, no `import_android_export` path.

## Parity tests

`reinterpreted`: these tests define the new behaviour; no Android test exists for it. The existing Android tests of the modifier
stack stay unaffected.

- **Stage comparison.** Table over (item stage in {exists, owned, equipped}) x (entry activation in {inactive, exists, owned,
  equipped}): active exactly when the entry is not `inactive` and stage weight >= entry weight; an item in the inventory only
  triggers `owned` and `exists` entries; an item in a slot triggers all three; `inactive` never applies even for an equipped item;
  `Activation::default()` is `Inactive` and a JSON entry without the field parses as `Equipped`.
- **Default is unchanged.** Every shipped `equipment.json` row serialises back byte-identically (no `activation` written); the
  existing `gear_modifiers` tests pass unchanged.
- **Source and origin.** An owned entry yields `ModifierSource::Owned` (rank 55), `Origin::Earned` (active for an ironman),
  `on_elder_isle` true; an exists entry yields rank 60; the equipped entry keeps rank 50 and its trace.
- **No stacking by default.** Three copies of an item with an `owned` entry give one term.
- **Milestone clamping.** `every = 50`, `stack_max = 4`: copies 0, 49, 50, 199, 200, 10_000, `u32::MAX` give stacks 0, 0, 1, 3, 4, 4,
  4; the global `max_stacks` also clamps a larger `stack_max` supplied by an unvalidated mod; a threshold row gives 1 when met and 0
  when not, and rows add (two met thresholds and a repeating row of 2 give 4, clamped).
- **Curve determinism.** `linear`, `diminishing` (`n/(n+k)`), step table and piecewise table give fixed expected `f64` bit patterns
  for n in {0, 1, 2, 5, 19, 20, 21, 1000}; the same values are asserted on every CI target; a golden file of curve outputs is
  compared bit for bit; a `mul` entry with `value = 1.5` and a curve gives `1 + 0.5 * s`.
- **Closed form.** A property test shows `curve_scale` for `n = 4_000_000_000` returns without iterating (bounded work measured by a
  step counter on the table search: at most `ceil(log2(points)) + 1` probes).
- **Cache invalidation by version.** (a) A change of an unwatched inventory key does not bump the version; (b) 49 -> 50 copies of a
  watched key bumps it once and the memoised value of an affected (kind, scope, context) is recomputed; (c) 12 -> 13 copies with
  `every = 50` does not bump it; (d) equipping an item rebuilds only `Equipment` terms (the `Owned` and `Exists` term vectors keep
  their allocation and identity); (e) blessing expiry through `next_wakeup()` bumps the version once; (f) a registry built
  incrementally equals a registry built from scratch for a random sequence of 1000 state changes (full-rebuild oracle).
- **Variables.** An override from a higher layer changes the resolved `every`; a chain of variables resolves to the last number; a cycle is V49; the resolved
  numbers contain no `Var` nodes at runtime.
- **Content.** One positive and one negative fixture per rule V42-V54; the shipped content has no V42-V54 error or warning.
- **Sigil relation.** A sigil on an equipped host is active, on an unequipped host dormant (D16), independent of any `owned` entry
  of the same host.

## Open questions

- **Where do charms live?** `modifiers` exists only on `EquipmentData` (needs a `slot`). Options: a non-wearable `charm` slot, or
  `modifiers` on `items.json` rows. Not decided here.
- **`Predicate` wrapper or extend `Requirement`?** The proposal wraps (gates unchanged); extending would let quests and shops use
  `has_in_inventory` and `max_health` too.
- **Rank values.** `Owned` 55 and `Exists` 60 are provisional; they order the trace and the `mul` sequence relative to Gear (50)
  and Sigil (45). Revisit when pets and potions fix their ranks.
- **Equipped items and the inventory map.** Whether an equipped item is also counted in `inventory_copies` is decided in
  `state-model.md` (not read for this proposal): `unverified`. It changes whether a worn copy counts towards `every`.
- **Sockets on a charm.** A host with sigils and activation `owned`: which stage activates its sigils? D16 says equipped for
  equipment; the generalisation is not specified.
- **Event on threshold.** Does the engine emit `Event::ModifierChanged` when a milestone crosses, or do clients diff the version?
- **Curve id and table key.** Each curve "has its own id"; the sketch uses the table key as the id. Confirm there is no separate
  `id` field.
- **Documents outside `proposals/` that should change:** `docs/sdk/state-model.md` (derived registry), `docs/sdk/engine-api.md`
  (Bonuses view fields), `docs/proposals/core/modifiers.md` (sources `Owned`, `Exists`, stage in the trace),
  `docs/proposals/core/content-types.md` (rules V42-V54, `variables.json`, `curves.json`),
  `docs/proposals/core/sockets-and-sigils.md` (the host-active rule expressed through `item_stage`),
  `docs/architecture/decisions/0003-equipment-modifiers-tags-and-sets.md` (the "equipped only" statement), a new ADR for the
  stage list if the authors want one.
- **Facts not verified:** the exact Android line of the potion consumption at `acb5e303` (`:759` as cited, `:760` in the working
  tree); that `HeirloomStats.kt` is the only heirloom code path (taken from `core/modifiers.md` and `combat/heirloom-stats.md`);
  `state-model.md` handling of equipped items; whether the 9-decimal rounding of `resolve` interacts with curve outputs at
  `stack_max` (not tested).

## Decision log

- `2026-12-07` - open: proposal written. Design items M1-M13 were accepted by the authors on 2026-12-07 before writing and are
  recorded as the design, not as questions. Validator ids V42-V54 continue after `core/sockets-and-sigils.md` (V36-V41).
- `2026-12-07` — naming rule applied: variables and curves use `doc` (author-facing, required, V53); `desc_key` stays the player-facing
  text key of a modifier entry.
- `2026-12-10` — authors' decisions from the Phase 3 grilling (desktop `docs/sdk/open-decisions.md`, Q32, Q35): variables may refer to
  variables (no arithmetic, cycles rejected by V49); `table:key` where a field names several kinds; the curve form `quadratic` added.
- `2026-12-10` — Phase 3 landed the first slice only: `variables.json` with references between variables (cycles rejected)
  and `curves.json` with the `quadratic` form. The other curve forms, `max_stacks`, milestones and activation stages are
  not implemented; the decision stays `open`.
