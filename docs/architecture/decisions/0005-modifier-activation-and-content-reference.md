# ADR 0005: Modifier activation, milestones and a generated content reference

> Status: accepted (2026-12-07). Design only: nothing here is built in the Phase 2 branch; see *Consequences* for the order of work.

## Context

ADR 0003 made gear boosts content, but they are active only while the item is equipped, and the stack has no notion of an item
that gives a bonus while it is merely carried. Grilling the open questions of the sockets, currencies and attribution
proposals (2026-12-07) showed that sigils, charms and global modifiers all need the same thing: a way for content to say
*when* a modifier is active, and optionally *how it grows*. The authors also asked for the SDK to describe its own content
model, so authors and modders can see every usable table, field, variable and object.

Details live in the proposals [`core/modifier-activation`](../../proposals/core/modifier-activation.md) and
[`core/content-reference`](../../proposals/core/content-reference.md). This ADR extends [ADR 0003](0003-equipment-modifiers-tags-and-sets.md).

## Decision

### Activation stages

- Every modifier entry of an item has an optional `activation`. Content writes a stage **name**; the stage list is a closed
  enum in code (`inactive`, `exists`, `owned`, `equipped`) with internal weights used only for comparison, so a stage can be
  added or re-weighted without touching content.
- An entry is active when the item's current stage is at or above the entry's `activation`. `inactive` is the null value and
  never applies, so an uninitialised entry can not leak a bonus.
- An omitted `activation` means `equipped`: all shipped content keeps its meaning. `exists` (a global modifier, active as soon
  as the content loads) must be written explicitly and is warned about by the validator, so global modifiers are never silent.
- Each stage maps to a stack source: `equipped` stays `Gear`; `owned` and `exists` are new sources (`Owned`, `Exists`;
  ranks provisional). `combat_stat` and `tool_efficiency` stay `equipped` only; set rows only use `equipped`.

### Milestones, curves and variables

- No stacking by default. An entry may opt in to `milestones`: threshold rows (a `Requirement` extended with
  `has_in_inventory` and `max_health`) and repeating rows (`per`, `every`), with trigger values written inline as a literal or
  a `{ "var": ... }` reference. `stack_max` is required on repeating rows, clamps instead of failing, and is bounded by a
  content-wide ceiling.
- A `curve` (own table `curves.json`) maps stacks to a scale using only `+ - * /`, so results are identical on every platform.
- Global variables (`variables.json`) are static, flat and resolved at load; live game state is read through named predicates,
  never through variables.

### One aggregated, cached modifier structure

- All terms are aggregated with a pointer to their origin (table, key, entry), their stage, their reached stacks and an optional
  description key. The cache keeps per-source dirty flags and a version counter and memoises resolved values per version, so no
  lookup rebuilds the stack.

### A generated content reference

- Doc comments on the content types are the single source of descriptions (a `schemars`-style derive, subject to dependency
  vetting). The SDK produces a static reference (tables, types, fields) and a dynamic one (what the loaded content defines,
  mods included); a ratcheting test requires new fields to be documented, and the generated files are committed and checked for
  staleness in CI.
- Naming: `doc` is the author-facing, English, required documentation field of new dynamic-table entries (never shown to
  players, never a text key); `description` / `desc_key` are the player-facing text keys.

## Consequences

- Order of work: the content reference tooling first, then variables, curves and modifier activation, then sockets and sigils,
  then currencies and shops. Content changes follow the usual path: proposal, tests, code.
- No shipped item uses `owned` or `exists` yet; which items become charms is a separate content decision.
- ADR 0003's deferred list ("ranks for pets, sigils, potions and capes") is now owned by the activation and sockets proposals.
- Deferred: finer-grained cache invalidation (a dependency graph per term), more stages, and a debt mechanic for currencies
  (see [`core/currencies`](../../proposals/core/currencies.md)).
