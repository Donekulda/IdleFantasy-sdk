# Sessions — rules

Rules, formulas and data tables of the domain as implemented by the SDK, with links to the proposals they came from.

> Status: draft - the game clock is implemented; sessions, the queue and offline settlement are not.

## Game clock

Code: `crates/if-core/src/time/`. Source: [`core/game-clock`](../../proposals/core/game-clock.md),
[ADR 0008](../../architecture/decisions/0008-game-clock-and-offline-settlement.md).

- Game time counts ticks: `ticks_per_game_second` (10) per game second, copied into the save.
- While the game is open, game time follows the monotonic reading. Without one, or after a reboot, it follows the
  wall clock. It never goes backwards.
- On load and wake-up, the time since the current save stamp is added. A wall clock earlier than that stamp adds
  nothing and is reported.
- Scheduled work runs at the first cycle boundary (`cycle_seconds`, 60) at or after it is due, in due order, then in
  the order it was added.
- A rate other than 1.0 (warp) speeds game time up; it has no cost or limit yet.
- Clock kinds per category come from the `clock_<category>` string variables, `real` by default.
- Not built: offline settlement, `offline_cap`, limiting paid time by clock trust, calendar resets.

## Chances and rolls

Code: `crates/if-core/src/rng/`. Source: [`core/entropy`](../../proposals/core/entropy.md),
[ADR 0009](../../architecture/decisions/0009-chances-entropy-and-luck.md).

- The generator is `rand_pcg::Pcg64Mcg`. A stream is `fork(seed, domain, counter)`; session streams count up, day
  streams use the day and the world seed (the save's seed unless the host shares one).
- A chance is a whole number on `chance_scale` (10 000). Exactly 0 and 1 stay exact; other values never become either.
- Entropy `e` blends a chance toward one half and a table's weights toward their mean. Never, always, weight 0, ranges
  and the rounding roll are exempt.
- Chaos intervention: with chance `chaos_intervention_max * e^2` a pick yields one more outcome without replacement,
  up to the table's limit and the encounter's shared cap. An extra from an exclusive group already picked is dropped.
- Not built: converting content chance fields at load (callers convert with `Chance::from_f64`), the table fields in
  content, `expected_count`.

## Luck and integrity

- Luck is reserved only: the modifier kinds `luck` and `anti_luck`, whom a roll favours, and the Cargo feature `luck`.
- `crates/if-core/src/integrity.rs` ([ADR 0010](../../architecture/decisions/0010-save-integrity-module.md)) holds the
  verdict (only `Verified` keeps Ironman) and the backward-clock signal.
- Anti-cheat checks are switched by variables: `anticheat_enabled` (all of them) and `clock_trust_enabled`, both on.
  The clock check flags a wall clock more than `clock_skew_tolerance_seconds` (120) before the last save. The switches
  hold for every game mode; a signal changes no verdict yet. Open: what a far-forward clock means.
