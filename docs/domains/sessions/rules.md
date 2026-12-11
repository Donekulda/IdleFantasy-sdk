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
- Not built: offline settlement, `offline_cap`, clock trust, calendar resets. Clock kinds per category default to
  `real` and cannot be set from content, because variables hold numbers only.
