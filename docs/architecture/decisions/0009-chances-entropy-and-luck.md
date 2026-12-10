# ADR 0009: Chances, entropy and chaos intervention

> Status: accepted (2026-12-08). Design only: nothing here is built yet; see *Consequences* for the order of work.

## Context

Android rolls `nextDouble() < chance` with an unseeded global `Random`, keeps some chances as literals in code and has no weighted tables
beyond enemy spawns. The SDK needs reproducible, portable rolls, and the authors wanted a global lever that pushes every outcome toward
chance. Details live in the proposal [`core/entropy`](../../proposals/core/entropy.md). Fail chances of effects are
[ADR 0007](0007-spheres-effects-and-policy.md); the settlement strategy that draws in bulk is [ADR 0008](0008-game-clock-and-offline-settlement.md).

## Decision

- Every **chance** is an unsigned integer on `chance_scale` (default 10 000, fixed per save). Content keeps floats 0.0-1.0, converted at
  load with round to nearest; a non-zero chance never becomes 0 and a chance below 1.0 never becomes certain (clamp and warn). Multipliers,
  percent bonuses and weights are not chances.
- All rolls are seeded through the `Rng` port, in the `Rolls` helpers; callers never handle entropy.
- **Entropy** is a variable (default 0) plus the modifier `Entropy`. Chances blend toward a coin flip, `p' = p + (0.5 - p) * e`; weights
  toward the mean; ranges are unaffected. Entropy 0 is the designed chances.
- **Chaos intervention** (named luck intervention until 2026-12-10) on every weighted resolution: chance = curve(`e`) (default
  `max * e^2`, `chaos_intervention_max` 50%), one extra draw without replacement, chained up to `chaos_intervention_max_extra` (default
  1), set per table and `exclusive` groups (the extra is dropped, not redrawn), skipped at entropy 0, modifier `ChaosIntervention`. It is
  neutral. Luck as a stat of entities is a separate mechanic ([`core/luck`](../../proposals/core/luck.md)).
- (2026-12-10) Chances of exactly 0 and 1.0, weight 0 and the rounding roll are exempt from entropy. Day generation forks from a world
  seed that defaults to the save's own and may be supplied by the host.

## Consequences

- Order of work: Phase 3 builds first `ChanceScale`, `Chance` and the load conversion with a `Defaults` struct, and the seeded `Rng` with
  `fork`; then the integer blend functions and `Rolls::chance`, `range`, `fraction`, `pick`; then chaos intervention and the two modifier
  kinds; `expected_count` when `simulate` of ADR 0008 is built. It needs neither currencies, sockets nor activation.
- Validator rules V56-V59 (V55 belongs to the content reference); the `gear_modifiers.rs:46` test changes; `variables.json` gains
  `chance_scale`, `entropy`, `chaos_intervention_max`, `chaos_intervention_max_extra`; `curves.json` gains the `quadratic` form and the default chaos curve.
  `encounter_rate` is removed from the schema and content.

### Decided on 2026-12-10

The former open questions are answered in the proposal (*Decided (2026-12-10)*): exemptions above; spawn tables set chaos intervention per
table and an extra outcome is a reinforcement (shared cap with luck reinforcements); `quadratic` curve form; expected values in closed-form
settlement; per-save day seeds; imported pet battles show frames only; seeded streams kept; `encounter_rate` removed.
