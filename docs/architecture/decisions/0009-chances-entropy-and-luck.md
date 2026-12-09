# ADR 0009: Chances, entropy and luck intervention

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
- **Luck intervention** on every weighted resolution: chance = curve(`e`) (default `max * e^2`, `luck_intervention_max` 50%), one extra
  draw without replacement, chained up to `luck_intervention_max_extra` (default 1), opt-out per table and `exclusive` groups (the extra
  is dropped, not redrawn), skipped at entropy 0, modifier `LuckIntervention`. Luck is neutral.

## Consequences

- Order of work: Phase 3 builds first `ChanceScale`, `Chance` and the load conversion with a `Defaults` struct, and the seeded `Rng` with
  `fork`; then the integer blend functions and `Rolls::chance`, `range`, `fraction`, `pick`; then luck intervention and the two modifier
  kinds; `expected_count` when `simulate` of ADR 0008 is built. It needs neither currencies, sockets nor activation.
- Validator rules V56-V59 (V55 belongs to the content reference); the `gear_modifiers.rs:46` test changes; `variables.json` gains
  `chance_scale`, `entropy`, `luck_intervention_max`, `luck_intervention_max_extra`; `curves.json` gains the default luck curve.

### Open questions for the authors

All in the proposal's *Open questions*:

- Are exact 0 and exact scale chances (and weight 0) exempt from blending; is the rounding roll a chance.
- What an extra outcome means for enemy spawn tables; whether `curves.json` gains the `quadratic` form.
- Entropy and luck in closed-form settlement; shared or per-save day seeds; pet battle replays; the unused `encounter_rate`.
- The stream mechanism (master seed, `fork`, per-session streams) is a proposed addition beyond the decisions.
