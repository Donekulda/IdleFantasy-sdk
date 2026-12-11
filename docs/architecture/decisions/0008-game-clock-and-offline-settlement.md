# ADR 0008: Game clock, cycles, warp and offline settlement

> Status: accepted (2026-12-08). Design only: nothing here is built yet; see *Consequences* for the order of work.

## Context

Android reads the device wall clock in 182 places, compares expiry stamps lazily, drains the queue to pay for time away and wakes up
with one alarm per session plus a watchdog. That makes rule code impure and leaves no room for a faster or slower game. The grilling
(2026-12-07/08) fixed a game clock of its own. Details live in the proposal
[`core/game-clock`](../../proposals/core/game-clock.md). Active-set expiry is [ADR 0007](0007-spheres-effects-and-policy.md); the
seeded stream used by `simulate` is [ADR 0009](0009-chances-entropy-and-luck.md).

## Decision

- Game time is a `u64` count of **ticks**. `ticks_per_game_second` is a variable (default 10), fixed per save; content writes game
  seconds or minutes, never ticks. The wall clock (`Clock` port) drives a **heartbeat**: a stored anchor plus a rate; a warp multiplies the rate.
- Scheduled work (session ends, expiry, charges, resets, event windows) runs only at **cycle** boundaries; the cycle is a variable
  (default one game minute). Work is up to one cycle late, never early. The heartbeat is a rate, never a loop: the clock jumps to the next
  cycle that has work.
- **Offline settlement** is a trait on a game-mode sphere (the base sphere sets the default): `segmented` (first), `simulate`
  (segments plus a stochastic draw, no reduction), `essence` (time essence turned into warp; last). Cuts only at active-set changes, rates
  fixed per segment. `offline_efficiency` is a base variable (default 1.0) that the save's modifiers (`OfflineEfficiency`) raise or lower, above
  1.0 too, and it applies to every strategy; `offline_cap` (variable with layers and modifier `OfflineCap`) is optional and unset by
  default. Names: `time_essence` and `elder_essence`, never "essence" alone. All expiry is in game time.
- (2026-12-10) The game clock always runs; real time is used for the save stamps (previous and current save), for resets and windows of
  categories set to `real`, and for time away at load and wake-up; a negative time away is zero. Each reward-limiting category (daily,
  guild and weekly quests, bounty refresh and refill, daily and purchase limits, event windows) has a clock kind `game | real`, default
  `real`. The base game does not continue after the queue (`continue_last: false`).

## Consequences

- Order of work: Phase 3 builds first `GameTime`, `ClockConfig`, `Heartbeat` at rate 1.0, the `Clock` port with a fake clock, the
  `Scheduler` with cycles, `advance` and `next_wakeup`, and the queue as scheduled work; no warp, no settlement. Then effect expiry and
  event windows once the active set of ADR 0007 exists; then `segmented` with cap and efficiency; later `simulate`, warp and `essence`.
- New variables: `ticks_per_game_second`, `cycle_seconds`, `offline_cap`, `offline_efficiency`, `daily_reset_hour`, warp cost; the
  `ContentDuration` form for every duration in content.
- Android's queue drain, `backdateMs` plumbing and lazy expiry disappear at adoption step 3; alarms stay in the client, driven by `next_wakeup()`.

### Decided on 2026-12-10

The former open questions are answered in the proposal (*Decided (2026-12-10)*): no `continue_last`, no cap, a per-save modifiable
efficiency, a clock kind per category, warp values starting as references to `ticks_per_game_second` (to be revisited after currencies
and playtesting) with no maximum duration, a one-minute cycle, and every added mechanism kept. Still open: whether `clock_trust` applies
to every game mode or only to Ironman.

Update 2026-12-11: clock trust is configurable, as one of the anti-cheat checks that can be switched off
(`anticheat_enabled`, `clock_trust_enabled`), for every game mode. The far-forward clock rule is still open.
