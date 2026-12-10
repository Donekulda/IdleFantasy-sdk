# ADR 0007: Spheres, effects and the policy

> Status: accepted (2026-12-08). Design only: nothing here is built yet; see *Consequences* for the order of work.

## Context

Android encodes who and where the player is as booleans (`ironman`, `onElderIsle`) and timed bonuses as bare expiry stamps, with about
40 ad hoc guards at call sites. The pre-Phase 3 grilling (2026-12-07/08) replaced this with one model, so that content, not code, says
which rules apply in a situation. Modifiers lose their `Origin` and per-term `on_elder_isle` (see [ADR 0003](0003-equipment-modifiers-tags-and-sets.md)
and [ADR 0005](0005-modifier-activation-and-content-reference.md)); typed IDs are [ADR 0006](0006-typed-ids.md).

Details live in the proposal [`core/spheres-and-effects`](../../proposals/core/spheres-and-effects.md). Time is
[ADR 0008](0008-game-clock-and-offline-settlement.md), rolls are [ADR 0009](0009-chances-entropy-and-luck.md).

## Decision

- A **sphere** is a named bundle of rules, modifiers and traits the player is in; several at once. Kinds: game mode, realm (exactly one
  active, a group), event. Spheres are content (`spheres.json`); the activation kinds are closed in code (`chosen_at_start`, `travel`,
  timed/calendar, `always`). Ironman and the Elder Isle are content spheres, not flags.
- An **effect** is a timed or charged bonus (`effects.json`): modifiers, rules, traits, a duration or charges, a `group` (at most the group's limit
  active; the blessing limit is a variable, default 1), `refresh` (extend, replace, stack), `stack_max`, `upgrades_to`. Potions stay items; a `consumable` trait names the effect.
- The **active set** is one list of `{ source, since, until?, param? }` with `Until = At(game time) | SessionEnd | Charges(n)`. A session
  uses the set active at its start.
- The **policy**: rules `{ effect: allow | deny { overridable }, action, selector }`, default allow, a deny wins unless it is
  overridable and an allow lifts it, `extends` inheritance, every decision
  carries a reason. Actions are a closed list in code; selectors are content. Decisions are cached per active-set version; the modifier
  filter (action `apply_modifier`) is compiled to a per-term bitmask. `SkipReason` is `Denied(ActiveSourceId) | OtherScope` (widened 2026-12-10).
- `Grant::Effect { effect, op: Apply | Extend | Refresh | Upgrade }` lets any granting source apply effects. In combat only potions of
  the equipped pouch are usable; the pouch is read-only during combat; `fail_chance` and failure outcomes are decided.

## Consequences

- Order of work: Phase 3 builds, after the types, the `ActiveSet` with spheres only, `Policy` and the modifier bitmask on a manual clock
  (it needs only `GameTime`); then effects with constant durations once the scheduler of ADR 0008 exists; then consumables, the pouch and
  `fail_chance` once `Rolls` of ADR 0009 exists; then content tables and the importer. Commands, views and events are Phase 5.
- Validator rules V60-V66; the kinds `EffectDuration`, `ApplyFailChance`, `PouchSlots` are added to `ModifierKind`.
- Proposals to update with decision-log entries: `core/modifiers`, `core/currencies`, `core/sockets-and-sigils` (already logged 2026-12-08).

### Decided on 2026-12-10

The former open questions are answered in the proposal (*Decided (2026-12-10)*): the Elder Isle denies exactly what Android skips, written as a
wildcard deny over modifier sources with `except` and `kinds`; at the blessing limit a different blessing is refused and replaced only when
the player names it (`replace`); allow rules stay and lift only overridable denies, Ironman denies are final; the pouch stays locked until
settlement; the signature demotion lives in the SDK `integrity` module ([ADR 0010](0010-save-integrity-module.md)); Ironman copies Android;
every added mechanism is kept except `group_conflict`.
