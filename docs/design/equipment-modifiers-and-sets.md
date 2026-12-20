# Equipment modifiers and sets

Generic gear boosts, item tags and equipment sets: content shape, validation, evaluation and the client views. Sets are an
original SDK feature with no Android counterpart, so per the
[proposal workflow](../process/proposal-workflow.md) they need no proposal; this document is their specification. The gear boost
entries are shared with [`proposals/core/modifiers.md`](../proposals/core/modifiers.md) (which owns the stack, the kinds and the
Android mapping) and [`proposals/combat/heirloom-stats.md`](../proposals/combat/heirloom-stats.md) (heirloom base/max values).

> Status: draft. **Implemented so far (2026-12-06):** the content shape of gear modifiers, tags and sets and the validator
> rules V20, V21 and V23 in `if-content`; `gear_modifiers`, `set_modifiers`, `set_views` and the `SetCache` in `if-core::modifiers`
> (the cache memoises evaluations per loadout and `requires` outcome). Decided by the authors on 2026-12-06 (decisions 11-21 of the Phase 1 review, revised the same day, see
> Decision log). Rust appears only as type and signature sketches. The decisions are recorded in
> [ADR 0003](../architecture/decisions/0003-equipment-modifiers-tags-and-sets.md).

## Scope and phases

- **Content shape, folding of legacy fields, validator rules and the pure functions** `gear_modifiers`, `set_modifiers` and
  `set_views` are plain functions of equipment and content: no state, no clock, no RNG.
- **Phase 1 ships** (decided 2026-12-06): the equipment-set content table, its validator, piece counting, active-row
  selection and `SetView`, together with the gear content. A per-item sets query for the tooltips of **unequipped** items
  comes later with the UI (deferred, not designed here).
- **Engine wiring is Phase 3** (collect/settlement and modifiers). Nothing here changes a running Android session before then.

## Gear boosts on equipment (summary)

Every `EquipmentData` entry has a `modifiers` list. Each entry has a `kind` (any `ModifierKind`), an optional skill scope
(global, or one skill; narrower scopes such as one activity or one resource are deferred), an `op` (`add` or `mul`) and a
`value`. The `tool_efficiency` kind is **scope-driven**: a skill-scoped entry gets the tool tier bonus (`+0.25` per tier above
the resource, from the item's own `requirements[skill]`), a global entry (e.g. a ring speeding up everything) never does; for the
skill being worked the planner uses the tier-adjusted value and `gear_modifiers(equipped, Some(skill))` omits exactly those
entries, so nothing is applied twice (`proposals/skills/tool-efficiency.md`). Defaults: `tool_efficiency` defaults to `mul`; `xp`, `yield` and `coins` default to `add` in percentage points; every
other kind states its `op`. The nine Android `*_efficiency` fields are folded into this list at load, like `requires` and
`traits` in ADR 0002, so Android JSON stays importable. Heirloom entries carry `base` (item level 1) and `max` (item level
`MAX_LEVEL`) instead of `value`; resolve lerps all of them with one factor. Combat stat fields stay plain fields; combat
kinds (`damage_dealt`, `damage_taken`, `combat_stat` with a stat target) are accepted by content and the stack in Phase 1 and
wired into the simulators in roadmap phase 4. The full rules (composition, floors, rounding, trace) are in `proposals/core/modifiers.md`.

## Tags

Items gain a free-form, **open** `tags` list (strings, default empty) next to the closed behaviour `traits` of ADR 0002:

| | `traits` | `tags` |
| --- | --- | --- |
| Vocabulary | closed; an unknown tag fails validation | open; any string, authored by content and mods |
| Meaning | binds an entry to code behaviour, with parameters | descriptive; read only by selectors (sets) and later queries |
| Parsed into | a typed enum | a set of interned keys |

Tags carry no rules by themselves. A mod may add a tag to its own items to make them join an existing generic set.

## Equipment sets

A new content table `equipment_sets.json` (shape `File`, keyed by set key; layers replace whole entries by key, per
`content-and-text.md`).

```json
{
  "iron_vanguard": {
    "name": "set_iron_vanguard",
    "selector": { "items": ["iron_helm", "iron_body", "iron_legs", "iron_boots"] },
    "requires": { "skill": { "defense": 20 } },
    "stacking": "cumulative",
    "thresholds": [
      { "pieces": 2, "modifiers": [ { "kind": "combat_stat", "stat": "defense_bonus", "op": "add", "value": 4 } ] },
      { "pieces": 4, "modifiers": [ { "kind": "damage_taken", "op": "mul", "value": 0.95 } ] }
    ]
  },
  "forager": {
    "name": "set_forager",
    "selector": { "tags": ["forager"] },
    "stacking": "highest",
    "thresholds": [
      { "pieces": 2, "modifiers": [ { "kind": "yield", "skill": "woodcutting", "value": 5 } ] },
      { "pieces": 3, "modifiers": [ { "kind": "yield", "skill": "woodcutting", "value": 10 },
                                    { "kind": "xp", "skill": "woodcutting", "value": 5 } ] }
    ]
  }
}
```

(The `requires` expression above only illustrates the Requirement framework of ADR 0002; its exact vocabulary belongs to that
framework.)

| Field | Meaning |
| --- | --- |
| `name` | text key of the set name (keys only in content; the client resolves the text) |
| `selector` | which equipped items count as pieces: **either** `items` (an explicit list of item keys, a *named* set) **or** `tags` (a list of tags an item must **all** carry, a *generic* set), never both; the validator rejects a set with both |
| `requires` | optional Requirement. If unmet the set contributes nothing, but its pieces still count for **other** sets |
| `stacking` | `cumulative` (default) or `highest`; applies to the rows of this one set only, never between sets |
| `thresholds` | the **bonus thresholds**: `{ pieces: N, modifiers: [...] }`, each `modifiers` list with the same shape as gear boosts. (Called thresholds, not tiers: "tier" already means tool tiers and prestige tiers.) |

```rust
// if-content: new table `equipment_sets` (File, keyed by SetKey); `Content::equipment_sets`.
pub struct EquipmentSetData {
    pub name: TextKey,
    pub selector: SetSelector,
    pub requires: Option<Requirement>,
    #[serde(default)] pub stacking: SetStacking,           // Cumulative is the default
    pub thresholds: Vec<BonusThreshold>,
}
pub struct SetSelector { pub items: Vec<ItemId>, pub tags: Vec<Tag> }   // exactly one of the two is non-empty (validator)
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetStacking { #[default] Cumulative, Highest }  // closed; clients map it to a localised label
pub struct BonusThreshold { pub pieces: u32, pub modifiers: Vec<GearModifier> }
```

### Counting pieces

- A piece is an **equipped item (one loadout position)** that matches the selector (an `items` selector: the item key is
  listed; a `tags` selector: the item carries every listed tag). Each loadout position counts **once**. Loadout positions
  (weapon_atk, weapon_str, weapon_ranged, weapon_magic, head, ...) are a **state-model** type, not content: the only slot
  enum in content is `EquipSlot`.
- An item may belong to several sets. Every set is evaluated **independently**; all results go into the one modifier stack,
  composed under the rules of `proposals/core/modifiers.md` (add terms summed, mul terms multiplied in sequence, clamped).
- **Heirlooms count as pieces** (by item key and tags). Set bonuses are **not scaled** by heirloom level: the values are used
  as authored.

### Stacking

- `cumulative` (default): **every reached threshold applies**, and each row holds only its **increment** (a row for 4 pieces
  states what 4 pieces add on top of the 2-piece row).
- `highest`: **only the highest reached threshold applies**; its values are **totals** (the 3-piece row restates the kinds of the
  2-piece row it replaces).
- The mode never reaches across sets: two sets that both match always both apply.

### Entering the stack

Set modifiers enter the stack with source `Gear` (the same source rank as item modifiers; the source order is boost, blessing,
prestige, gear) and a provenance
`SetBonus { set, pieces }`. The resolve trace therefore carries the **set key and threshold**: **one entry per modifier of each
active row in cumulative mode, and one active row in highest mode**. Within the `Gear` source, ties are broken by a stable key
(item terms first, then set terms by set key and threshold), never by insertion order.

```rust
// if-core/src/modifiers/sets.rs  (pure)
/// `pos` is the state-model loadout position (where the item is worn), NOT a content enum; it only identifies the piece.
pub struct EquippedItem<'c> { pub pos: LoadoutPos, pub id: &'c ItemId, pub data: &'c EquipmentData }
pub fn set_modifiers<'c>(content: &'c Content, equipped: &[EquippedItem<'c>], ctx: &RequirementContext<'_>) -> Vec<Modifier>;
pub fn set_views<'c>(content: &'c Content, equipped: &[EquippedItem<'c>], ctx: &RequirementContext<'_>) -> Vec<SetView<'c>>;
```

`RequirementContext` is whatever the Requirement framework needs to answer `requires` (player level, skills, flags); sets add
no state of their own.

## Views for clients

Clients get a read-only `SetView` for every **relevant** set (at least one equipped piece matches, including sets that are
inactive).

```rust
pub struct SetView<'c> {
    pub key: &'c SetKey,
    pub name: &'c TextKey,                       // client resolves the text
    pub stacking: SetStacking,                   // closed enum: the client maps it to a localised label and shows
                                                 // whether the set is `highest` or `cumulative`
    pub pieces_counted: u32,                     // equipped pieces that match the selector
    pub pieces_matched: Vec<(LoadoutPos, &'c ItemId)>,     // which equipped pieces matched
    pub pieces_max: u32,                         // the `pieces` value of the set's HIGHEST threshold (for "3 of 6")
    pub thresholds: Vec<ThresholdView<'c>>,      // every row, reached or not
    pub inactive: Option<InactiveReason>,        // Some when `requires` is unmet, with the reason
}
pub struct ThresholdView<'c> { pub pieces: u32, pub modifiers: Vec<GearModifierView>, pub active: bool }
pub struct GearModifierView { pub kind: ModifierKind, pub skill: Option<SkillId>, pub stat: Option<CombatStat>,
                              pub op: ModifierOp, pub value: f64 }          // defaults resolved, content units
#[non_exhaustive] pub enum InactiveReason { RequirementUnmet(RequirementRef) }
```

Labels for kinds are built by the client from `modifier_kind_<name>`; no display text crosses the boundary. A coarse FFI call
returns the whole list (`Engine.setViews(): List<SetView>` in Kotlin; unsigned counts saturate into `Int`).

## Validator

Rule id **V23** (equipment sets; V17-V19 are the requirement rules, V20 gear boosts, V21 tags, V22 the tower; V24 and V25 are the armour recipe rules, `proposals/combat/light-armour.md`). Gear boost rules (V20) are in `proposals/core/modifiers.md`; set rows are checked
with the same per-list rules (known kind and skill, value range, no duplicate `(kind, scope, op)` within one row).

**Reject:**

- an unknown item key in `selector.items`;
- a selector with neither items nor tags, **or with both** (the selector is either an item list or a tag list);
- `pieces` not strictly increasing across the thresholds;
- a row that needs more pieces than the selector can match (more than the number of items the selector matches that can be
  worn together, counted by distinct `EquipSlot` with each weapon item counted once; for a `tags` selector this is evaluated on
  the merged content, after layers);
- a row with no modifiers.

**Warn (never fail the load):**

- a tag in the selector that no item carries (mod layers may add some later);
- in `cumulative` mode, a row that repeats a lower row's modifier unchanged (it would apply twice);
- in `highest` mode, a row that drops a kind an earlier row had (the values are totals, so the higher row should restate it).

Penalties (negative values) are legal on the piece itself or on any set row; **no warning** is raised for them (the earlier
"net penalty on a kind no row mentions" warning was dropped, decided 2026-12-06).

## Text

Content stores keys only: the set name key (`name`), and the stable keys `modifier_kind_<name>` for kinds; clients build labels
and the localised stacking label from the closed enums. No display text is stored in content or crosses the boundary.

## Open questions

- **Meaning of `pieces_counted` and `pieces_matched`.** Decision 21 lists "pieces counted and pieces matched"; this document
  reads *counted* as the number towards thresholds and *matched* as the equipped `(position, item)` pairs. (`pieces_max` is
  decided: the `pieces` value of the highest threshold.) Confirm, or drop `pieces_matched`.
- **The loadout position type.** `EquippedItem` and `pieces_matched` identify a piece by a state-model loadout position
  (`LoadoutPos`), which the state model must define (weapon_atk/_str/_ranged/_magic and the other positions). Content has no
  such enum (decided). Confirm that the state model owns it.
- **Deferred, explicitly open: sets of an item that is not equipped.** An item tooltip may want "this item belongs to set X"
  before it is worn; a per-item sets query comes later with the UI (decided 2026-12-06 to defer), not specified here.

## Decision log

- `2026-12-06` — draft: decisions 11-21 of the Phase 1 review (generic `modifiers`, tags, the `equipment_sets.json` table,
  stacking modes, set views, validator rules).
- `2026-12-06` — draft (revised): (1) the second slot enum is gone; only the content enum `EquipSlot` remains, loadout
  positions are a state-model concern. (3) `tool_efficiency` is scope-driven, with the double-count rule
  (`gear_modifiers(equipped, Some(skill))`). (6) Source order boost, blessing, prestige, gear. (8) A set selector is either an
  item list or a tag list (the validator rejects both); `pieces_max` is the `pieces` value of the highest threshold; the
  "net penalty on a kind no row mentions" warning is dropped; Phase 1 ships the set table, validator, piece counting,
  active-row selection and `SetView`; the per-item sets query for unequipped items is deferred to the UI work. ADR 0003 written.
  The phase question and the selector question are closed.

## Related

- [Modifiers proposal](../proposals/core/modifiers.md), [heirloom proposal](../proposals/combat/heirloom-stats.md),
  [tool efficiency proposal](../proposals/skills/tool-efficiency.md).
- [ADR 0002](../architecture/decisions/0002-content-model-layers-and-text.md): requirements, traits, layers, text keys.
- [ADR 0003](../architecture/decisions/0003-equipment-modifiers-tags-and-sets.md): gear modifiers, tags and equipment sets as
  content. It extends the ADR 0002 content conventions with folding of legacy fields into a generic list, an open `tags`
  vocabulary next to the closed `traits`, and a new content table whose rows reuse the gear shape.
