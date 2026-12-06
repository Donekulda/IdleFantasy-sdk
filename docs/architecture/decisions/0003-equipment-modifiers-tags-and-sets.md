# ADR 0003: Equipment modifiers, tags and sets as content

> Status: accepted (2026-12-06). Implementation is phased; see *Consequences*.

## Context

Android gear carries nine hard-coded `*_efficiency` fields and a few combat stat fields; there is no other gear boost, no
item tagging and nothing like an equipment set. The modifier proposal
([`core/modifiers`](../../proposals/core/modifiers.md)) needs one place where gear states its boosts, and the authors want
equipment sets as an original SDK feature. A Phase 1 review with the authors (2026-12-06) settled the shape; the details are
in the [design document](../../design/equipment-modifiers-and-sets.md) and the proposals
[`core/modifiers`](../../proposals/core/modifiers.md), [`skills/tool-efficiency`](../../proposals/skills/tool-efficiency.md)
and [`combat/heirloom-stats`](../../proposals/combat/heirloom-stats.md). This ADR extends the content conventions of
[ADR 0002](0002-content-model-layers-and-text.md).

## Decision

### Generic gear modifiers

- Every equipment entry has a `modifiers` list: `kind` (any `ModifierKind`), a scope (global or one skill; narrower
  scopes deferred), `op` (`add` or `mul`) and `value`. Defaults: `tool_efficiency` is `mul`; `xp`, `yield` and `coins` are
  `add` in percentage points.
- The nine legacy `*_efficiency` fields are **folded into this list at load**, like `requires` and `traits` in ADR 0002, so
  Android JSON stays importable; legacy fields are never written back. A legacy field plus an equivalent explicit entry is
  an error. Heirloom entries carry `base` and `max` instead of `value` and are resolved with one factor.
- Combat stat fields stay plain fields; combat kinds (`damage_dealt`, `damage_taken`, `combat_stat` with a stat target)
  are part of the closed `ModifierKind` from the start (accepted by content and the stack in Phase 1, read by the
  simulators in Phase 2).

### Scope-driven tool efficiency

- `tool_efficiency` is selected by its **scope**, not by the slot the item sits in. Only a skill-scoped entry receives the
  `+0.25` per tier above the resource, using the item's own `requirements[skill]`; a global entry gets no tier bonus.
  Heirloom tools use the wielder's level in the item's `heirloom_skill`, capped at the gate level.
- No double counting: for the skill being worked the planner takes the tier-adjusted skill-scoped values and
  `gear_modifiers` leaves exactly those entries out; all other modifiers enter the stack unchanged.
- Content has one slot enum, `EquipSlot` (closed, 19 values). There is no second slot enum and no `heirloom_slot`; loadout
  positions are a state-model concern. The credited heirloom is found by `heirloom_skill` (weapons also by `combat_style`).

### Open `tags` next to closed `traits`

- Items gain an **open** `tags` list (any string, default empty), descriptive and read only by selectors and queries. The
  behaviour-binding `traits` of ADR 0002 stay **closed**. A mod may add tags to its own items to join an existing set.

### Equipment sets

- A new content table `equipment_sets.json` (layers replace whole entries by key). A selector is **either** an item list
  **or** a tag list (all tags must be carried); a set with both is rejected. Optional `requires`.
- Bonus thresholds (`pieces`, `modifiers`) with a per-set `stacking`: `cumulative` (default, every reached row applies, rows
  hold increments) or `highest` (only the highest reached row, rows hold totals). Stacking never reaches across sets.
- Sets enter the modifier stack with source `Gear` and a provenance carrying set key and threshold; heirlooms count as
  pieces; set bonuses are not scaled by heirloom level. The client gets a `SetView` per relevant set.

### Composition, negatives and floors

- Add terms are **summed**, mul terms **multiplied in sequence**, then rounded to **9 decimals**, then clamped. Source
  order is boost, blessing, prestige, gear; the rank only decides trace order and ties.
- Negative values (penalties) are legal on every kind; each kind has a floor (or cap) in code and every clamp is marked in
  the trace. Time boosts are speed multipliers (duration = base / speed).

## Consequences

- The Kotlin `EquipmentData` record loses nine efficiency properties and gains `modifiers` and `tags` (adoption step 2).
- Gear content, the set table, its validator, piece counting and `SetView` ship in Phase 1; engine wiring is Phase 3.
- Deferred: a sets query for items that are not equipped (with the UI), narrower modifier scopes, ranks for pets, sigils,
  potions and capes, cape fields, coin/yield composition at collect time.
