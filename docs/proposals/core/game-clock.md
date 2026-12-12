# Proposal: Game clock, heartbeat, cycles and offline settlement

- **Decision:** accepted (2026-12-08, see Decision log)
- **Fidelity:** reinterpreted (the session model, the 60 frames and the "simulate at start, settle at collect" flow are kept
  faithfully; the time base, the expiry mechanism and the offline rule are an SDK design that Android does not have)
- **Reference:** IdleFantasy-android @ `acb5e303`
- **Owns:** game time in ticks, cycles and the scheduler, the heartbeat, warp, offline settlement (the trait `offline_settlement`, `offline_cap`,
  `offline_efficiency`), clock trust (the trait `clock_trust`), the `Clock` port, resets on the game clock and `ContentDuration`, the content
  form of a length of time. The active set, effects, spheres and the events of leaving the active set are
  [`core/spheres-and-effects`](spheres-and-effects.md); chances, the `Rng` port helpers and streams are [`core/entropy`](entropy.md). Those
  are linked, not restated here.
- **Marking:** anything this proposal added beyond the decisions of 2026-12-08 was tagged **proposed addition**; the authors decided
  every one on 2026-12-10 (see *Decided (2026-12-10)*).

## Origin

- **Source:** time handling is spread over the Android code base; the load-bearing places are
  - `app/src/main/kotlin/com/fantasyidler/repository/SessionRepository.kt:90-177` (`startSession`, `startWorkerSession`: `startedAt`,
    `endsAt`, alarm), `:188-214` (`bossFightEndMs`, `realDurationMs`), `:240-248` (`hasTrustedClock`), `:267-313`
    (`completeOverdueSessions`), `:315-324` (`markAllExpiredWorkerSessions`), `:332-388` (`recoverActiveSession`), `:506-514`
    (`scheduleAlarm`), `:526-527` (`SESSION_DURATION_MS`, `CLOCK_SKEW_TOLERANCE_MS`);
  - `app/src/main/kotlin/com/fantasyidler/receiver/SessionAlarmReceiver.kt:52-82` (alarm handler, `backdateMs`);
  - `app/src/main/kotlin/com/fantasyidler/repository/QueuedSessionStarter.kt:206-` (`startNextQueued`), `:338-342` (`actualChargeMs`),
    `:364-471` (`insertNextQueuedAsOffline`), `:502-` (`startQueuedAction`), `:1198-` (`startSession`);
  - `app/src/main/kotlin/com/fantasyidler/simulator/SkillSimulator.kt:415-422` (`sessionDurationMs`);
  - `app/src/main/kotlin/com/fantasyidler/repository/BoostRepository.kt:32-48`, `ChurchRepository.kt:34-38,108-157`,
    `PlayerRepository.kt:255-280,1283-1344,1425-1432` (timed bonuses), `BuffNotificationScheduler.kt:16-50`,
    `receiver/BuffAlarmReceiver.kt:15-28`;
  - `app/src/main/kotlin/com/fantasyidler/data/model/SkillSession.kt:27-31,75-80` (stored times and clock anchors).
- **Kind:** repository logic + ViewModel logic + platform scheduling (a data model for the stored times).
- **Purpose:** an activity is simulated once at its start, finishes after a duration, queued activities follow it, boosts and blessings
  run for a while, resets happen on a calendar, and everything has to come out right after the phone was off for hours. Android
  solves this with the device wall clock plus `AlarmManager` plus a 1 second watchdog.
- **Behaviour:**
  1. **Time source.** There is no clock abstraction. `System.currentTimeMillis()` is read in 182 places of 49 files (count of
     `currentTimeMillis` and `elapsedRealtime` under `app/src/main/kotlin`); every default parameter `now: Long =
     System.currentTimeMillis()` of rule code (`BoostRepository.kt:32,40`, `MercenaryRepository.kt:50,80`,
     `PlayerRepository.kt:1577,1629`) makes a rule impure. Rule-relevant reads: boost and blessing expiry (below), mercenary contracts
     (`MercenaryRepository.kt:50-53,58`), race change cooldown of 24 h (`PlayerRepository.kt:971,1747`), calendar events
     (`SeasonalEventRepository.kt:40-41`, `SeasonalCalendar.kt:70`), resets (`WeeklyQuestRepository.kt:51-64` returns the next Monday at
     the reset hour in the device time zone; the daily and the seasonal bounty reset use `dailyQuestRepo.nextResetMs`,
     `SeasonalEventRepository.kt:150,200`). The rest (`GlobalStateRepository.kt:20,35`, `exportedAt` `PlayerRepository.kt:1901`,
     `characterCreatedAt` `:2241`, UI countdowns in `util/Extensions.kt:89,104`) are timestamps for display or bookkeeping.
  2. **Session model.** A session is simulated at its start as 60 frames, stored with `startedAt`, `endsAt = startedAt + durationMs`
     (`SessionRepository.kt:107-113`). The nominal duration is one hour (`:526`) shortened by Agility: `minutes = (60 - maxReduction *
     (level-1)/98) * chronos` with `maxReduction = 20 + floorReduction`, clamped to at least one minute, in millisecond precision
     (`SkillSimulator.kt:415-422`). A frame is `1/60` of the session (`SessionRepository.kt:208` uses `full / 60`; boss: duration
     divided by `durationMinutes`, `:190-192`), so with 40 to 60 minute sessions a frame lasts 40 to 60 seconds; it is not a fixed minute.
     A boss, a dungeon or the tower can end early (`bossFightEndMs`, `deathAlarmOffsetMs`, `:188-214`).
  3. **Wake-ups.** One `AlarmManager` alarm per session at `endsAt` (or the early-end offset): `setExactAndAllowWhileIdle`, falling back to
     `setAndAllowWhileIdle` (`:506-514`). Doze can delay it by hours, so the Home screen runs a watchdog every second
     (`ui/viewmodel/HomeViewModel.kt:378-386`) that calls `completeOverdueSessions` (`SessionRepository.kt:267-313`), and
     `recoverActiveSession` runs at app start (`HomeViewModel.kt:352`; `SessionRepository.kt:332-388`). `collectSession` repeats the check
     once more (`HomeViewModel.kt:732-736`). All of them compare `now >= endsAt` (boss: `now >= bossFightEndMs`) and need `hasTrustedClock`.
  4. **Queue drain (the offline rule today).** When a session completes, the overdue time `now - endMs` becomes a budget `catchUpMs`;
     `insertNextQueuedAsOffline(catchUpMs)` pops the next queued entry and inserts it as an already completed, back-dated session if its
     estimated duration fits in the budget and returns the charge (`actualChargeMs`, `QueuedSessionStarter.kt:338-342,364-399`), repeated
     until nothing fits; the remainder starts the next entry back-dated (`startNextQueued(backdateMs)`, `SessionRepository.kt:277-283`,
     `SessionAlarmReceiver.kt:63-80`). What Android pays for time away is therefore bounded only by the queue length (3 by default, more with the Queue
     Master building and the Monument; `docs/sdk/sessions-and-time.md` step 6); there is no offline cap, no efficiency reduction and no
     per-span rate change. Frames are simulated at insertion time with the player state of that moment (`levelAtStart`,
     `consumedMaterials`), not at the back-dated start.
  5. **Clock trust.** Every non-completed session is stamped with `startElapsedMs = elapsedRealtime() - backdateMs` and
     `startBootCount` (`SessionRepository.kt:120-121,169-170`). `hasTrustedClock` returns `true` unless the character is ironman, the
     anchor or boot count is missing, the boot count changed, or the monotonic delta is negative; otherwise it demands
     `now - startedAt <= elapsedSinceStart + 120 000 ms` (`:240-248,527`). A failed check leaves the session incomplete (alarm,
     watchdog, `recoverActiveSession`, collect and `markAllExpiredWorkerSessions` all skip it); it is not a rejection of the player's
     action but a refusal to advance. Tested in `SessionClockTrustTest`.
  6. **Timed bonuses (where Android applies them, with citations).**
     - State is a bare expiry stamp in `PlayerFlags`: `xpBoostExpiresAt`, `prestigeXpBoosts[skill]`, `activeBlessingKey` +
       `activeBlessingExpiresAt`. Expiry is **lazy**: nothing clears the stamp; the helpers compare it with `now` at call time
       (`BoostRepository.kt:32-34`, `ChurchRepository.kt:34-37`, UI remaining time `HomeViewModel.kt:641-646` with `coerceAtLeast(0)`).
       The expiry alarm only posts a notification (`BuffAlarmReceiver.kt:15-20`, scheduled in `BuffNotificationScheduler.kt:16-28`).
     - Durations: purchased boost 48 h and prestige boost 48 h (`PlayerRepository.kt:1739-1742`); blessing duration is
       `townRepo.blessingDurationMs(flags) * boostRepo.blessingDurationMultiplier(flags)` read once at activation
       (`ChurchRepository.kt:141-148`; `TownRepository.kt:153`), never recalculated afterwards. Refresh rules: a boost is refused while
       running (`PlayerRepository.kt:1307`), a reward boost extends it (`:1336-1337`); the same blessing extends
       (`ChurchRepository.kt:144-145`), a different one is refused while one is active (`:110-111`).
     - **XP is multiplied at collect time with the time of the collect, not of the session.** `collectSession` reads the flags once and
       builds `boostFactorFor`, `blessingXpMult`, `blessingCoinMult` (`HomeViewModel.kt:748-760`); the per-session application goes
       through `applySessionResults`, which calls `boostRepo.xpMultiplier(...)` with the default `now` (`PlayerRepository.kt:270`;
       likewise `:1235,1293`). Frames themselves carry unboosted XP; only item rates that depend on gear and level are baked in at start.
     - **Expiry during a session.** The session still collects with whatever is active at collect: a boost that was active for the whole
       session but expired before the player pressed Collect adds nothing to that session; one bought after the session ended but before
       Collect doubles all of it. Nothing in the code records which bonuses were active at the start (`SkillSession` has no such field;
       `xpBoostMultAtQueue` at `HomeViewModel.kt:623` is a display estimate of the queue, rescaled when the multiplier changes).
     - **Expiry between session end and collect.** Same: the bonus is judged at collect. There is no per-segment accounting.
     - `PlayerRepository.kt:1457-1468` swaps or clears a blessing that the new prestige level no longer allows; ironman inertness
       (`BoostRepository.kt:33,45`, `HomeViewModel.kt:757-759`) is covered by `core/spheres-and-effects`.
  7. **Resets.** Daily, weekly, guild and seasonal bounty resets store a frozen `nextResetAt` computed from the device time zone and the
     reset hour (`WeeklyQuestRepository.kt:51-64,144`); a reset is rolled when a screen or a collect finds `now >= nextResetAt`
     (`guildRepo.ensureGuildDailiesRefreshed()` at `HomeViewModel.kt:744`). Farming patches carry an alarm only for the notification
     (`FarmingRepository.kt:275-279`).
- **Inputs / data:** `PlayerFlags` stamps, `SkillSession.startedAt/endsAt/startElapsedMs/startBootCount`
  (`data/model/SkillSession.kt:27-31,75-80`), blessing and event JSON (`app/src/main/assets/data/blessings.json`, seasonal event templates;
  `unverified` for the exact asset names of events), `Settings.Global.BOOT_COUNT` (`SessionRepository.kt:254-256`).
- **State & side effects:** Room rows (sessions, player flags), `AlarmManager` alarms, notifications (`SessionNotificationManager`).
- **Callers:** `HomeViewModel` (init `:352-386`, collect `:732-736,1475,1659-1671`), `TowerViewModel`, `SessionAlarmReceiver`,
  `BootReceiver`, `ChurchViewModel`, `ShopViewModel` (`:623`), the Pet Arena and the worker starters. Tests:
  `app/src/test/kotlin/com/fantasyidler/repository/SessionClockTrustTest.kt`, `receiver/SessionAlarmTest.kt`,
  `repository/OfflineCatchUpMutexTest.kt`, `repository/IsleQueueEndTimeTest.kt`, `ui/viewmodel/IsleDirectCombatDurationTest.kt`,
  `simulator/SkillSimulatorPureTest.kt` (`sessionDurationMs`, `:53-75`), `ui/viewmodel/IsleChurchCollectTest.kt`.
- **Platform coupling:** `System.currentTimeMillis`, `SystemClock.elapsedRealtime`, `Settings.Global.BOOT_COUNT`, `AlarmManager`,
  `PendingIntent`, `PowerManager` wake lock, Doze behaviour, Room, coroutine `delay(1_000)` ticker, `Calendar` with the device time zone.

## Proposal

- **Target:** `if-core` (new module `time/`: `clock.rs` game time, heartbeat and warp; `schedule.rs` cycles and the work queue;
  `settle_offline.rs` offline settlement; `trust.rs` clock trust) with the `Clock` port next to the other ports of Phase 3
  (`docs/sdk/engine-api.md:133-140`; no `Clock` exists in `crates/` yet). Variables come from `if-content` (`variables.json`, see
  Dependencies). Settlement trait parameters live in `if-content/src/traits.rs`. The engine surface (`advance`, `next_wakeup`, views)
  is Phase 5; Phase 3 builds the core and the port.
- **Replaces:** the time base of every rule in Android (all `System.currentTimeMillis()` defaults of rule code), `completeOverdueSessions`,
  `recoverActiveSession`, the queue drain (`insertNextQueuedAsOffline`, the `backdateMs` plumbing, `actualChargeMs`), `hasTrustedClock`,
  the lazy "compare the stamp with now" expiry, and the per-collect evaluation of boosts and blessings. See *Replaces (expanded)* below.
- **Shape:**

```rust
/// Game time: a count of ticks since the save's origin. Only moves forward.
pub struct GameTime(pub u64);
/// A length of game time in ticks. Content never writes ticks; it writes game seconds, minutes or hours.
pub struct GameSpan(pub u64);
/// The content form of a length of time: `{ "seconds": n }`, `{ "minutes": n }` or `{ "hours": n }`. Owned here; effects, offers and
/// every other table that carries a duration use it. Converted once with the save's ratio (hours kept on 2026-12-10 next to the decided
/// seconds and minutes).
pub enum ContentDuration { Seconds(u64), Minutes(u64), Hours(u64) }
impl ContentDuration { pub fn to_span(self, cfg: &ClockConfig) -> GameSpan { todo!() } }

/// Per-save clock configuration, copied from variables when the save is created and never re-read from content.
pub struct ClockConfig {
    pub ticks_per_game_second: u32,   // variable, default 10
    pub cycle: GameSpan,              // variable `cycle_seconds` (default 60 game seconds), converted once
}

/// Rate and anchor: where the wall clock and the game clock agreed last, and how fast game time runs since.
pub struct Heartbeat {
    pub anchor_wall: Timestamp,       // epoch ms from Clock::now() at the anchor
    pub anchor_mono: Option<Monotonic>,
    pub anchor_boot: Option<u64>,
    pub anchor_game: GameTime,
    pub rate: Rate,                   // 1.0 normally; a warp multiplies it
}
/// Fixed point, parts per thousand; integer arithmetic with u128 intermediates, floor.
pub struct Rate(pub u32);

impl Heartbeat {
    /// Game time at wall time `now`. While the app runs, game time follows the monotonic clock and never stops; real time is only
    /// compared at load and wake-up, where a negative gap counts as zero (decided 2026-12-10).
    pub fn game_now(&mut self, cfg: &ClockConfig, clock: &dyn Clock, trust: Option<&ClockTrust>) -> GameTime { todo!() }
    /// Earliest wall time at which game time reaches `t`; rounds up so a wake-up is never early.
    pub fn wall_at(&self, cfg: &ClockConfig, t: GameTime) -> Timestamp { todo!() }
}

/// Things that happen "at a time". Closed list in code; content only supplies the durations.
pub enum Work {
    SessionEnd { slot: SessionSlot },      // exact end tick kept for back-dating the next entry
    QueueStart { slot: SessionSlot },      // chained start, in due order with effect ends
    EffectEnd { source: ActiveSourceId },  // from core/spheres-and-effects
    ChargeReset, ResetDue(ResetKind),      // daily, weekly, guild, bounty
    SphereWindow { sphere: SphereId, edge: Edge },   // an event starts or ends
    WarpEnd, FarmReady { patch: u8 },
}
pub struct Scheduler { /* BTreeMap<(GameTime, u64 /*seq*/), Work>; derived from state, rebuilt on load */ }
impl Scheduler {
    pub fn push(&mut self, due: GameTime, w: Work) { todo!() }
    /// First cycle boundary at or after `due`: scheduled work runs there, never before.
    pub fn boundary(cfg: &ClockConfig, due: GameTime) -> GameTime { todo!() }
    pub fn next_due(&self, cfg: &ClockConfig) -> Option<GameTime> { todo!() }
}

pub struct Wakeup { pub at: Timestamp, pub reason: WakeupReason }   // WakeupReason is data for the client, not a command
pub fn advance(state: &mut GameState, content: &Content, clock: &dyn Clock) -> Vec<Event> { todo!() }
pub fn next_wakeup(state: &GameState, content: &Content) -> Option<Wakeup> { todo!() }

pub enum Edge { Start, End }
pub struct ClockTrust { pub tolerance: GameSpan }   // kept (2026-12-09): from the trait clock_trust on the game-mode sphere
/// Trait offline_settlement. The three strategies are decided; `continue_last` kept (2026-12-10), default false.
pub enum SettlementStrategy { Segmented { continue_last: bool }, Simulate { continue_last: bool }, Essence }
pub struct OfflineSettlement { pub span: GameSpan, pub segments: Vec<Segment>, pub dropped_by_cap: GameSpan }
pub struct Segment { pub from: GameTime, pub to: GameTime, pub set_version: u64 }
/// Decided 2026-12-10: which clock each reward-limiting category follows. One content variable per category, default `Real` (Android).
/// A change takes effect at that category's next refresh. A validation server is not a third kind: it is a real-time source behind
/// the `Clock` port.
pub enum ClockKind { Game, Real }
pub enum ClockCategory { DailyQuests, GuildDailies, WeeklyQuests, SeasonalBountyRefresh, BountyRefillCooldown, DailyLimits,
                         PurchaseLimits, EventWindows }
/// Stored in the save (decided 2026-12-10): the real time of the previous save and of the current save. Time away is
/// `now - current`; a negative value counts as zero and is reported to the `integrity` module (ADR 0010).
pub struct SaveStamps { pub previous: Timestamp, pub current: Timestamp }
/// `rng` is the stream forked for the settlement (`core/entropy`: `fork(master, domain, counter)`); `segmented` never touches it.
pub fn settle_offline(state: &mut GameState, content: &Content, span: GameSpan, rng: &mut impl Rng) -> OfflineSettlement { todo!() }
```

### Game time and the heartbeat

- Game time is a `u64` count of ticks. `ticks_per_game_second` is a variable, default **10**, copied into the save when the save is
  created and stored there (`ClockConfig`); a later change of the variable in content does not touch existing saves. Content writes
  durations as `ContentDuration` (`"duration": { "minutes": 60 }`), never in ticks, and the loader converts with the save's
  ratio. Changing the ratio changes precision, never gameplay: any duration that is a multiple of `1 / ticks_per_game_second` seconds
  converts exactly; others round to the nearest tick (at least one tick). Tests create saves with other ratios (1, 10, 1000).
- The `Clock` port still supplies wall time (`now`), `monotonic`, `boot_id` and `utc_offset_at`. The **heartbeat** converts them:
  `game_now = anchor_game + (now - anchor_wall) * ticks_per_game_second * rate / (1000 * 1000)` with `Rate` in parts per thousand,
  integer, floor, `u128` intermediate. A game second is a wall second at rate 1.0. The anchor lives in the save and is re-stamped at every
  rate change, so the floor never accumulates drift.
- **Game ticks only move forward, and the game clock always runs** (decided 2026-12-10). While the app runs, game time follows the
  `monotonic` reading, which the player cannot change. Real time is used for three things only: the save stamps (previous and current
  save), the resets and windows whose category is `Real`, and the time away measured at load and at wake-up (on phones the monotonic
  clock may pause during sleep, so a wake-up is treated like a load). If real time is earlier than the last save stamp (the clock was
  set back, a time zone bug), the time away is zero, the anchor is re-stamped and the event is reported to `integrity`; no time is lost
  afterwards and none is invented. A forward jump is paid out; that is the
  same as Android for a normal character, and ironman is protected by the trust trait below.

### Cycles and scheduled work

- Scheduled work (session ends, effect expiry, charges, resets, event windows, warp end) runs **only at cycle boundaries**. The cycle
  length is a variable (`cycle_seconds`, default 60 game seconds, i.e. 600 ticks at the default ratio). A piece of work due at game time
  `d` runs at `ceil(d / cycle) * cycle`: up to one cycle late, never early. An effect that ends at `d` therefore stays in the active set
  until that boundary; views show `remaining = max(0, until - now)`.
- Work that is due at the same boundary runs in `(due, sequence)` order, so a chained session start (due at the exact end of its
  predecessor) runs after the predecessor's end and sees the active set as it was at that tick: an effect that ended earlier is gone, one that
  ends later is still in. This is what makes "a session uses the active set at its start" correct for queued sessions that start back-dated,
  without storing history.
- The session end keeps its **exact tick** (`ends_at`) even though it is processed at a boundary; the next queue entry starts at that exact
  tick, so a long chain never drifts by one cycle per link. Frames stay 60 per session (one 60th of the session, as Android).
- The work queue is derived from state (running sessions, active-set `until`s, `next_reset_at`s, event windows, the warp) and is
  **rebuilt on load**; only the state is saved, never the queue. Idle cost is zero.

### The heartbeat is a rate, never a loop

- `advance(now)` computes `game_now`, then repeatedly takes the earliest piece of work, jumps the game clock to its boundary, runs everything
  due there and continues until no boundary lies at or before `game_now`. Boundaries without work are never visited.
  The cost is `O(w log n)` for `w` pieces of work in the span; the worst case of stepping through boundaries that all have work is one
  boundary per cycle: 7 days are 10 080 one-minute cycles, each costing `O(active entries)` (the pieces due at that boundary).
  Typical offline gaps contain a handful of boundaries (a few session ends, one or two effect ends). A client may call `advance` every
  frame; with nothing due it is a comparison.
- `next_wakeup()` returns the wall time (rounded up through `Heartbeat::wall_at`) of the next boundary with work, or `None`. The client
  schedules one alarm or timer for it; it never polls. A change that moves the next boundary (an effect applied, a warp started)
  changes the answer; the client re-reads it after each command, as in `docs/sdk/sessions-and-time.md`.

### Warp

- A **warp** is a temporary multiplier on the heartbeat rate (`Rate`), paid for with the currency `time_essence` (never "essence" alone).
  Everything runs on the same game clock, so sessions, effects and charges speed up together (resets: only categories set to `Game`, see Resets and calendar); frames are not re-simulated,
  their wall-time pacing for the live view just compresses.
- Starting a warp re-stamps the anchor and pushes `WarpEnd` at the game time where the paid time runs out (closed form: balance divided by
  the cost per game second, a content variable). Ending, or running out of `time_essence`, re-anchors at rate 1.0. `next_wakeup()` converts
  with the new rate. The cost, the allowed multiplier and the offline-to-essence rate are content variables, each starting as
  `{ "var": "ticks_per_game_second" }` (decided 2026-12-10; **starting values only, to be revisited after `core/currencies` is built and
  after playtesting**). There is no maximum duration: the `time_essence` balance is the only limit.
- Warp does not exist in the first build: Phase 3 runs rate 1.0 only; the anchor already stores `rate`.

### Offline settlement

Offline settlement is a **game rule** chosen by the trait `offline_settlement { strategy, ... }` on the game-mode sphere that the player
chose at save creation (the base content ships the default sphere; `core/spheres-and-effects`). `advance` has two parts for a long gap:

- **Part A, the plan (no new rule).** The running session and the queue keep their Android semantics: each queue entry starts at the exact
  end of its predecessor and is simulated with the active set at that tick (above). The Android queue drain, its `catchUpMs` budget,
  `actualChargeMs` and the `backdateMs` parameters disappear because the scheduler's clock is the budget.
- **Part B, the span after the plan** (the Part A/B split and `continue_last` kept on 2026-12-10). If the span between the end of the last plan entry and `game_now` is positive and the sphere's
  strategy continues the last activity (`continue_last`), the strategy pays it. Without `continue_last` the span is idle, exactly as in
  Android. The base sphere does not continue (`continue_last: false`, decided 2026-12-10); modes and mods may turn it on.

Strategies, **built in this order**:

1. **`segmented`.** The span is cut where the active set changes (an effect ends, an event starts or ends; a `SphereWindow` or `EffectEnd`
   boundary), nowhere else. Each segment is computed in **closed form** from the rates of its start (the same expected-value functions the
   simulators expose; XP and drops per game minute at `level_at_start`-style frozen inputs). **Level-ups inside a segment do not cut it**:
   the segment pays at the rates it started with, which under-pays slightly and keeps the cost one evaluation per segment. The result is
   multiplied by the offline efficiency. Fractions are carried from segment to segment and floored once at the end; no randomness.
2. **`simulate`.** The same segments, but each one gets a **stochastic draw** (a single draw per segment from a stream forked for the
   settlement; the closed-form count of trials is `Rolls::expected_count` of [`core/entropy`](entropy.md), with entropy, luck and chaos
   intervention applied as expected values, decided 2026-12-10) and multiplied by the offline efficiency like every strategy. It is not tick by tick.
3. **`essence`.** The span is not paid out; it becomes `time_essence` (a content variable converts game seconds to essence, starting value
   `{ "var": "ticks_per_game_second" }`), after the offline efficiency is applied, which the player spends on warps. Needs warp.

- **`offline_cap`** is an optional content variable, **unset by default** (no cap, as Android; decided 2026-12-10) (game minutes; a higher content layer may override it) raised by the modifier kind `OfflineCap`
  (an additive term); it is not a code constant and there is no host-side `EngineConfig`. It bounds the span of Part B (and of the
  `essence` conversion); the excess is dropped and reported (`dropped_by_cap`). It does not bound Part A, which is bounded by the queue
  length as in Android.
- **`offline_efficiency`** (decided 2026-12-10): the authors' variable is the **base**, default 1.0; the save's own modifiers (kind
  `OfflineEfficiency`, `add` and `mul` over the resolved stack) raise or lower it, above 1.0 too; the result is never below 0. It applies
  to every strategy. Order: time away -> `clock_trust` limit -> `offline_cap` (if set) -> x efficiency -> paid out or converted to
  `time_essence`.
- A session started during settlement uses the active set at its own start (like `level_at_start`); `segmented` uses the per-segment sets.
  Both read the same active-set versions (decisions are cached per version, `core/spheres-and-effects`).

### Clock trust

- **Kept (2026-12-09):** becomes the trait `clock_trust { tolerance_seconds }` on a game-mode sphere (Android: the ironman
  check, 120 s tolerance, `SessionRepository.kt:240-248,527`); `tolerance_seconds` defaults to the variable `clock_skew_tolerance_seconds`
  (120). The heartbeat stamps `anchor_mono` and `anchor_boot` with every anchor (everyone, as Android stamps
  everyone) and, when the trait is active and the boot id is unchanged, caps the wall delta: `delta = min(wall_delta, mono_delta +
  tolerance)`. It fails open exactly where Android does: no monotonic or boot data (`Clock` returns `None`), a changed boot id, a negative
  monotonic delta. It is deterrence, not security.
- Difference in shape: Android refuses to complete a session whose wall progress is untrustworthy; the cap makes the game clock advance
  only as far as it can be trusted, which has the same effect on every session, effect and reset at once and removes the five duplicated
  call sites.

### Resets and calendar

- Daily, weekly, guild and bounty resets keep the **frozen `next_reset_at`** rule (D42 of `core/currencies`): computed once from the wall
  calendar (the `Clock` port's `utc_offset_at` and the variable `daily_reset_hour`) when the set is generated, so a time zone change cannot reset
  early. The stored value is a `GameTime`: the wall instant is converted with the heartbeat at generation. Resets are `Work::ResetDue`
  and run at cycle boundaries. Decided 2026-12-10: each reward-limiting category has its own `ClockKind` variable (daily quests, guild
  dailies, weekly quests, seasonal bounty refresh, bounty refill cooldown, daily limits, purchase limits, event windows), default `Real`
  (Android). Activity (sessions, effects, charges, quest progress) always uses game time. A `Real` reset is a wall instant re-converted
  whenever the rate changes, so warp does not bring it closer; a `Game` reset follows warp. The switch exists so authors can test which
  combination players prefer; an idle game should not need to force daily visits, and that is a question for playtesting.
- Event spheres with calendar windows (month/day) are `SphereWindow` work. Whether those windows follow the warp or stay on the wall calendar is
  the `EventWindows` category (default `Real`: re-converted whenever the rate changes). Set to `Game`, warp reaches later seasons and a
  save cannot come back, which the authors accept as a test option.

### Dependencies on unbuilt work and how Phase 3 proceeds

| Needs | Owner | Phase 3 interim |
|---|---|---|
| `variables.json` (`ticks_per_game_second`, `cycle_seconds`, `offline_cap`, `offline_efficiency`, `daily_reset_hour`, warp cost) | `core/modifier-activation` M11 (V49, V53) | A `ClockVars` struct with compile-time defaults under the final variable names; the loader later fills it from `variables.json`, nothing else changes. |
| `Grant`, currency `time_essence` | `core/currencies` | Not needed before warp; no warp or `essence` strategy in the first build. |
| `Rng` port and stream forking | `core/entropy` (Phase 3) | Only `simulate` needs it; `segmented` is deterministic and does not. |
| Effects and the active set, `EffectEnd`, `SphereWindow`, traits `offline_settlement`, `clock_trust` | `core/spheres-and-effects` | Phase 3 builds the scheduler with `SessionEnd`, `QueueStart`, `ResetDue`; effect and sphere work kinds are added when the active set lands; until then the trait defaults are `segmented { continue_last: false }` and no trust. |
| Modifier kinds `OfflineCap`, `OfflineEfficiency` | `core/modifiers` (`ModifierKind` is `#[non_exhaustive]`) | Added with the first strategy; until then the variables are read without the stack. |

### Order of work

1. **Phase 3 first:** `GameTime`, `ClockConfig`, `Heartbeat` at rate 1.0, the `Clock` port with a fake clock for tests, `Scheduler` with
   cycles, `advance`/`next_wakeup`, the queue as scheduled work. No warp, no settlement.
2. With the active set: effect expiry, event windows, clock trust trait.
3. `segmented` settlement with `offline_cap` and `offline_efficiency`.
4. Later: `simulate` (needs [`core/entropy`](entropy.md)), warp and `essence`.

Interleaving with the other Phase 3 proposals (ADR 0008): step 1 needs nothing from them; step 2 needs the `ActiveSet` of
[`core/spheres-and-effects`](spheres-and-effects.md) (that proposal's step 1 needs only `GameTime` from step 1 here); `simulate` needs the
`Rng` and `Rolls` of `core/entropy`, which Phase 3 builds in parallel with step 1.

- **Engine integration:** command `Command::StartWarp { multiplier }` / `StopWarp` (later); `advance` and `next_wakeup()` as above. Events:
  `SessionCompleted`, `ResetRolled(kind)`, `OfflineSettled { span, dropped_by_cap, segments }`, `WarpEnded`. Views: `clock()` (game time, ratio, rate,
  warp), `session(slot)` (live interpolation from game time), effect remaining time, `LimitStatus.resets_at`. State touched: `GameState.clock`
  (heartbeat anchor and `ClockConfig`), the active set, `ResetClock` (`docs/sdk/state-model.md:52,71`).
- **Content:** new `variables.json` entries (`ticks_per_game_second`, `cycle_seconds`, `offline_cap`, `offline_efficiency`,
  `warp_cost_per_game_second`, `daily_reset_hour`, `clock_skew_tolerance_seconds`); the traits `offline_settlement`, `clock_trust` on the base game-mode
  sphere; the `ContentDuration` form (`{ "seconds": n }`, `{ "minutes": n }`, `{ "hours": n }`) in every table that carries a duration. No JSON asset of Android is
  needed: `blessings.json` keeps its fields, the 48 h constants become effect durations (`core/spheres-and-effects`).
- **Determinism & time:** no system clock anywhere in `if-core`; the only wall read is `Clock::now()` inside `advance` and `next_wakeup`,
  and `game_now` is derived from it with integer arithmetic. Game rules read `GameTime`, never `Timestamp`. `segmented` uses no RNG;
  `simulate` uses a forked stream; the workspace determinism lint (`clippy.toml`) already bans `SystemTime::now` in library code.
- **Text:** no strings. Events carry the span; the client chooses the notification (`BuffAlarmReceiver` texts stay in `strings.xml` or move
  to text keys such as `event.effect_expired`, `event.offline_settled`). Effect expiry is reported by `LeftActiveSet` of
  [`core/spheres-and-effects`](spheres-and-effects.md) (`LeftWhy::EXPIRED`); this proposal defines no effect event.
- **Persistence:** new save fields `clock: { ticks_per_game_second, anchor_game, anchor_wall, anchor_mono?, anchor_boot?, rate_permille,
  warp? }`; `next_reset_at` becomes a game time; `Until::At(game time)` in the active set. The scheduler is never saved. Importing an Android
  export: see *Data migration*.
- **Deviations:**
  1. **Timed bonuses are judged at the session start, not at collect** (Android: with the time of the collect, `HomeViewModel.kt:748-760`,
     `PlayerRepository.kt:270`). Decided (a session uses the active set at its start); the rule belongs to
     [`core/spheres-and-effects`](spheres-and-effects.md) (Deviation 1 there). The timing consequence here: a session is reproducible
     whenever the player taps Collect.
  2. **Expiry runs at cycle boundaries**: up to one cycle (default 1 game minute) after the nominal end, never early. Android's lazy check
     is exact to the millisecond. Reason: no per-tick work, one wake-up per boundary, deterministic order.
  3. **Time resolution is a tick** (default 100 ms) instead of a millisecond (`SkillSimulator.kt:421`, issue #1486 asks for ms precision).
     Reason: integer game time; precision is a variable of the save.
  4. **Kept (2026-12-10): the queue drain is gone**: no catch-up budget (`actualChargeMs`) and no per-entry estimate gate (`estimateDuration`); entries start at
     the exact end of the previous one and always run, in order. Android skips an entry whose *estimate* does not fit the remaining budget and
     starts it back-dated afterwards. Reason: the scheduler is exact; the estimate gate was a workaround for not having a clock.
  5. **Kept (2026-12-09): clock trust caps game time instead of refusing completion**, and is a trait of a
     game-mode sphere, not a hard-coded `ironman` check (that the ironman check leaves code is decided).
  6. **Offline settlement is a sphere rule with a cap, an efficiency and a strategy** (Android has none of the three). The base values were
     decided on 2026-12-10 (no continue, no cap, base efficiency 1.0): the SDK pays exactly what Android pays.
  7. **Effects follow warp** (decided: all expiry is game time); resets follow warp only for categories set to `Game` (default `Real`). Android has no warp.
  8. **Kept and reworded (2026-12-10): a wall clock set backwards gives zero time away**; the game clock keeps running on the monotonic
     clock and the event goes to `integrity`. Android keeps comparing the stored `endsAt` with the new wall value.
- **Alternatives:**
  - *Keep wall time as the unit* (Android's way: `Timestamp` ms everywhere, expiry compared with `now`): simplest, but warp, a per-save
    precision, replay and "pause while the app is closed" modes would each need a second time axis. Rejected by the authors.
  - *A fixed tick loop* (advance by `dt` per frame): rejected, per-tick work and a battery cost on Android.
  - *Exact expiry (no cycles)*: effects end at the tick. Costs one wake-up per effect end and one reordering of work; the cycle is the
    cheap choice and its lateness is a variable (`cycle_seconds = 1` approximates it).
  - *Cap the queue instead of `offline_cap`*: the Android behaviour; kept as Part A.
  - *Settle offline time tick by tick*: rejected (cost; `simulate` is one draw per segment).
- **Parity tests:**
  - Exact, from existing Android tests, against a fake `Clock`: `SessionClockTrustTest` cases (ironman trusted overdue completes;
    manipulated anchor keeps the game clock from passing the cap; normal character unaffected; a previous boot, a missing anchor and a
    negative monotonic delta fail open; the same for worker slots) become heartbeat tests with the cap formulation.
  - `SkillSimulatorPureTest` `sessionDurationMs` cases (`:53-75`): 60 min at level 1 to 40 min at 99, clamps and Chronos; expected ticks
    are minutes times 60 times `ticks_per_game_second`, within one tick of the Kotlin millisecond value.
  - New, define the reinterpreted behaviour: (a) ratio invariance (a one-hour session ends after the same wall time at ratios 1, 10, 1000;
    all produce equal rewards); (b) *never early, at most one cycle late* as a property test over random due times and cycle lengths;
    (c) `advance` twice with the same clock changes nothing the second time, a clock that moves backwards never un-completes anything;
    (d) a 7-day gap with one effect end and three queued sessions visits only boundaries with work (counted by a test hook), and a worst
    case of 10 080 busy boundaries finishes within a fixed time budget; (e) active set at start: an effect that ends mid-session applies to
    the whole session, one that starts mid-session applies to none, and a queued session started back-dated sees the set at its exact start;
    (f) `segmented` equals the sum of its segments computed one by one, cuts only at set changes, ignores level-ups inside a segment,
    carries fractions, honours `offline_cap` (the excess is reported) and `offline_efficiency`; (g) `next_wakeup()` is never earlier than
    the actual due boundary; (h) rebuild-on-load: saving and loading mid-queue yields the same wake-ups; (i) a save created with ratio 1
    and a save with ratio 1000 diverge in nothing but tick values.
  - Statistical parity is not needed here (no randomness in `segmented`); `simulate` is covered by `core/entropy` tests.

## Replaces (expanded)

- **Adoption step:** step 3 of the Android adoption path (`docs/sdk/bindings.md:62-63`): collect and settlement move behind
  `Command::Collect`, modifiers behind the stack, and `advance`/`next_wakeup()` take over the time-driven parts. The pure helpers that
  take a `now` argument (`BoostRepository.xpBoostFactor`, `ChurchRepository.activeBlessing`) are already replaceable at step 1 by wrappers
  that pass the engine's game time, but the whole unit (expiry at cycle boundaries, active set at start, queue as scheduled work) only
  makes sense once the engine owns state, i.e. step 4. Before it, the SDK needs: `Clock` port, `GameTime`/`Heartbeat`, `Scheduler`, the
  active set of `core/spheres-and-effects`, `variables.json` (or its Phase 3 stub), `Command::Collect` with the session context.
- **Removed from Android:**
  - `SessionRepository.kt`: `completeOverdueSessions` (`:267-313`), `markAllExpiredWorkerSessions` (`:315-324`), `recoverActiveSession`
    (`:332-388`), `recoverPetArenaSession` (`:391-400`), `recoverActiveWorkerSession` (`:402-422`), `hasTrustedClock`/`currentBootCount`
    (`:240-256`), `bossFightEndMs`/`realDurationMs` (`:188-214`, become `SessionPlan::effective_end`), the time fields of `startSession`
    and `startWorkerSession` (`:107-120,155-169`), the `CLOCK_SKEW_TOLERANCE_MS` constant (`:527`). `scheduleAlarm`/`cancelAlarm`
    (`:506-523`) **stay** but are driven by `next_wakeup()`.
  - `QueuedSessionStarter.kt`: `insertNextQueuedAsOffline` (`:364-471`), `actualChargeMs` (`:338-342`), the `backdateMs` and `offline`
    parameters of `startQueuedAction`/`startSession` (`:502`, `:1198`, and the call sites at `:571-1215`), `debugFinishActiveSessionWithRepeats`
    (`:477-500`); `startNextQueued` (`:206`) becomes the scheduler's `QueueStart`. `SessionAlarmReceiver.processSessionAlarm`
    (`:52-82`) shrinks to "call `advance`, show the notification the events ask for".
  - `BoostRepository.kt:32-48` (`xpBoostFactor`, `xpMultiplier` time defaults), `ChurchRepository.kt:34-37` (`activeBlessing`) and the
    expiry bookkeeping of `activateBlessing`/`activateXpBoost`/`grantXpBoostUnlocked` (`ChurchRepository.kt:141-155`,
    `PlayerRepository.kt:1302-1344`, `:1425-1432`) become effects (`core/spheres-and-effects`).
  - Reset helpers `WeeklyQuestRepository.nextResetMs` (`:51-64`) and the daily equivalent move to the SDK reset rule; the Android
    `Calendar` code disappears.
  - Assets: none.
- **Stays in Android:**
  - `AlarmManager` scheduling (`SessionRepository.scheduleAlarm`, `FarmingRepository.scheduleAlarm` `:275-279`), `PendingIntent`s,
    `BootReceiver`, wake locks, Doze handling and the notification channels: the app keeps one session alarm and one
    `BuffNotificationScheduler`-style alarm, both set from `Engine::next_wakeup()` after every command and every `advance`.
    `BuffNotificationScheduler.kt` and `BuffAlarmReceiver.kt` shrink to showing the notification for `Event::LeftActiveSet` with `EXPIRED`.
  - The `Clock` implementation: a Kotlin class over `System.currentTimeMillis`, `SystemClock.elapsedRealtime`,
    `Settings.Global.BOOT_COUNT` (`SessionRepository.kt:254-256`) and `TimeZone`.
  - The Home screen refresh. The 1 second watchdog (`HomeViewModel.kt:378-386`) becomes a UI timer calling `engine.advance()` when
    `nextWakeup()` passes (or every second; it is a comparison when idle).
  - Room tables for sessions and flags until step 4; `SaveSlotRepository`, `BackupScheduler`, the Compose countdown composables.
- **Kotlin-facing surface** (UniFFI; coarse, data crosses, errors as enums):

```kotlin
interface Clock {                       // callback interface implemented in Kotlin
    fun nowMs(): Long
    fun monotonicMs(): Long?            // SystemClock.elapsedRealtime
    fun bootId(): Long?                 // Settings.Global.BOOT_COUNT
    fun utcOffsetSeconds(atMs: Long): Int
}
data class ClockView(val gameTicks: ULong, val ticksPerGameSecond: UInt, val ratePermille: UInt, val warp: WarpView?)
data class WarpView(val multiplierPermille: UInt, val endsAtMs: Long)
data class Wakeup(val atMs: Long, val reason: WakeupReason)
enum class WakeupReason { SESSION_END, EFFECT_END, RESET, EVENT_WINDOW, WARP_END }
sealed class Event {
    data class SessionCompleted(val slot: SessionSlot) : Event()
    // effect expiry: LeftActiveSet (core/spheres-and-effects)
    data class OfflineSettled(val spanTicks: ULong, val droppedByCapTicks: ULong, val segments: UInt) : Event()
    // ResetRolled, WarpEnded ...
}
class Engine {
    fun advance(): List<Event>
    fun nextWakeup(): Wakeup?
    fun clock(): ClockView
    fun startWarp(multiplierPermille: UInt): WarpError?     // later
}
sealed class WarpError { object NotEnoughTimeEssence : WarpError(); object NotAvailable : WarpError() }
```

- **Call-site changes:**
  - `HomeViewModel.init` (`:352-386`): the four `recover*` launches and the watchdog loop become one `engine.advance()` plus rescheduling the
    alarm from `nextWakeup()`.
  - `HomeViewModel.collectSession` (`:732-736`): the "mark overdue completed" block is deleted (`advance` already did it); the boost and
    blessing multipliers at `:755-760` disappear into `Command::Collect`, which uses each session's start set. `:1475,1559-1561,1659-1684`
    likewise (the Tower collect and the worker collect call `hasTrustedClock` and rebuild multipliers).
  - `HomeViewModel.kt:540,623,641-646`: estimates and countdowns read `engine.view` (effect `remaining`, `estimated_xp` with the set the
    session would start with) instead of subtracting `System.currentTimeMillis()`.
  - `SessionAlarmReceiver` (`:52-82`): calls `advance()` and notifies from the events; `BootReceiver`: calls `advance()` and
    re-arms from `nextWakeup()`.
  - `ChurchViewModel`, `ShopViewModel.kt:623`, `SkillsViewModel.kt:259,549,612,737,853,1001`, `PrestigeViewModel`: no `now` arithmetic;
    effects are applied through commands and read through views (`core/spheres-and-effects`).
  - `TowerViewModel` (`hasTrustedClock` copies), `CarnivalViewModel`, `PetArenaRepository`, `MercenaryRepository.kt:50-80`,
    `FarmingViewModel`: replace `now` reads with views or `advance`.
- **Behaviour change for players:**
  1. A boost or blessing is judged at the **start** of a session (Deviation 1, owned by `core/spheres-and-effects`): waiting before Collect
     never loses or gains a bonus.
  2. Boosts, blessings, reset rollovers and queue completion can run up to one game minute later than the stated end, never earlier
     (Deviation 2).
  3. Sub-100 ms differences in session length (Deviation 3).
  4. A queue entry that did not fit the old catch-up estimate no longer waits; chained sessions start at the exact end of the previous
     one (Deviation 4).
  5. Ironman: a manipulated clock now slows the whole game down instead of freezing sessions (Deviation 5).
  6. Setting the phone clock back holds game time and loses no progress (Deviation 8).
  7. Warp, `time_essence`, an offline cap, an efficiency, `continue_last` and non-default strategies exist only if the base sphere or a
     mod turns them on; with the faithful defaults decided on 2026-12-10 an Android player notices nothing else.
- **Data migration:** yes, through `import_android_export`: `SkillSession.startedAt/endsAt` (ms) become game ticks relative to a game origin
  chosen at import so that no stamp maps below zero (`anchor_game = origin + (importWall - earliestStamp)` in ticks); `startElapsedMs` and
  `startBootCount` seed `anchor_mono` and `anchor_boot` (a session whose boot count differs is already fail-open); `xpBoostExpiresAt`,
  `prestigeXpBoosts`, `activeBlessing*`, `hiredMercenaries[].expiresAt`, `raceLastChangedAt` and reset stamps convert the same way, the
  boost and blessing stamps becoming active-set entries (`core/spheres-and-effects`). Past expiries are dropped. Room is unchanged until
  step 4; at step 3 Room keeps its ms columns and the wrapper converts per call with the engine's heartbeat anchor.

## Decided (2026-12-10)

1. **`continue_last` defaults to false**: the base game stops when the queue runs out, as Android; `segmented` does nothing for the base game.
2. **`offline_cap` is optional and unset by default. `offline_efficiency`** is a base variable (default 1.0) that the save's modifiers raise
   or lower (above 1.0 too, never below 0); it applies to every strategy and to the `time_essence` conversion.
3. **Clock kind per category**: daily quests, guild dailies, weekly quests, seasonal bounty refresh, bounty refill cooldown, daily limits,
   purchase limits and event windows each have a variable `game` or `real`, default `real`. A validation server is a real-time source
   behind the `Clock` port. A switch takes effect at the next refresh.
4. **Warp values** (cost per game second, multiplier, offline-to-essence rate) start as `{ "var": "ticks_per_game_second" }`; starting
   values only, revisited after currencies and playtesting. No maximum duration.
5. **One-minute cycle** accepted; parity compares totals per session, not frames.
6. **Proposed additions** all kept: the Part A / Part B split and `continue_last`; removing the queue drain; `clock_trust` capping game time;
   the `hours` form. The backward-clock rule is reworded: the game clock always runs (monotonic while open), the save stores the real time
   of the previous and current save, a negative time away is zero and reported to `integrity`, and a wake-up is handled like a load.
7. **Closed-form settlement** uses expected values of entropy, luck and chaos intervention, so being offline does not dodge bad luck.

## Open questions

- **Clock trust scope:** whether `clock_trust` applies to every game mode or only to Ironman, and the exact rule for a clock set far forwards.
- **Docs to change:** `docs/sdk/sessions-and-time.md` (frame length wording, queue catch-up superseded, save stamps), `docs/sdk/state-model.md`
  (`ResetClock` per category, `SaveStamps`), `docs/sdk/engine-api.md` (`advance` description, wake-up).
- `unverified`: the exact Room column list consumed by the import for event windows and the seasonal asset names; the grep above counts 182
  time reads and was not classified line by line.

## Decision log

- `2026-12-08` — written and accepted: decided by the authors while grilling the Phase 0-2 open questions (desktop
  `docs/sdk/todo/phase-*.md`); the points listed under *Open questions* remain undecided and are marked with who decides (the authors).
- `2026-12-09` — consistency pass against `core/spheres-and-effects` and `core/entropy`: `EffectExpired` removed (expiry is `LeftActiveSet`, owned
  by spheres); `RngPort` renamed to the `Rng` of `core/entropy`; "resets follow warp (decided)" corrected to a proposal; `ContentDuration`
  defined here and used by `Effect.lasts`; the variable `daily_reset_hour` named; additions beyond the decisions tagged and listed once
  (question 8); the session-start snapshot deviation points to its owner.
- `2026-12-09` — authors' answer (decision value unchanged): `clock_trust` is kept and used. The device clock already gives the time since
  the last run and so the `time_essence` credit; `clock_trust` limits that credit when the clock cannot be trusted. Still open: a clock set
  backwards or far forwards, and whether it applies to every game mode or only to ironman. Tracked in the desktop `docs/sdk/open-decisions.md`.
- `2026-12-10` — authors' decisions on every former open question (see *Decided (2026-12-10)*): no `continue_last`, no cap, efficiency as a
  per-save modifiable base, clock kind per category with real time by default, warp values referencing `ticks_per_game_second`, the game
  clock always runs and the save keeps the previous and current save stamps, expected values in closed-form settlement.
- `2026-12-10` — Phase 3 landed `GameTime`, `ClockConfig`, `Heartbeat` (with `set_rate`), the `Clock` port and `FakeClock`,
  the cycle `Scheduler`, `SaveStamps` and `ClockVars` ([sessions rules](../../domains/sessions/rules.md)). `advance`,
  `next_wakeup`, work kinds, settlement and clock trust wait for sessions and the active set. Clock kinds are a per-save
  struct: `variables.json` holds numbers only, so content cannot set them yet.
