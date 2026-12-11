//! Game time and the heartbeat that turns clock readings into it.

use serde::{Deserialize, Serialize};

use super::{Clock, Monotonic, SaveStamps, TimeAway, Timestamp};

/// Ticks since the save's origin.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct GameTime(pub u64);

/// A length of game time in ticks. Content never writes ticks.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct GameSpan(pub u64);

/// Per-save clock configuration, copied from the variables when the save is created.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClockConfig {
    pub ticks_per_game_second: u32,
    pub cycle: GameSpan,
}

/// Speed of game time against real time in thousandths: [`Rate::NORMAL`] is one game second per second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rate(pub u32);

impl Rate {
    pub const NORMAL: Self = Self(1_000);
}

/// Ticks per millisecond and thousandth of rate is `ticks_per_game_second / SCALE`.
const SCALE: u128 = 1_000 * 1_000;

fn ticks(cfg: &ClockConfig, rate: Rate, millis: u64) -> u64 {
    let t = u128::from(millis) * u128::from(cfg.ticks_per_game_second) * u128::from(rate.0) / SCALE;
    u64::try_from(t).unwrap_or(u64::MAX)
}

/// Where the clock and game time agreed last, and how fast game time runs since.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heartbeat {
    anchor_wall: Timestamp,
    anchor_mono: Option<Monotonic>,
    anchor_boot: Option<u64>,
    anchor_game: GameTime,
    rate: Rate,
    /// The latest game time handed out; game time never goes below it.
    last: GameTime,
}

impl Heartbeat {
    /// Starts counting from `game` at the clock's current reading, at the normal rate.
    pub fn new(game: GameTime, clock: &dyn Clock) -> Self {
        Self {
            anchor_wall: clock.now(),
            anchor_mono: clock.monotonic(),
            anchor_boot: clock.boot_id(),
            anchor_game: game,
            rate: Rate::NORMAL,
            last: game,
        }
    }

    /// Restarts the clock after a load or a wake-up: the time away since the last save is added to `saved`.
    pub fn resume(
        cfg: &ClockConfig,
        clock: &dyn Clock,
        saved: GameTime,
        stamps: SaveStamps,
    ) -> (Self, TimeAway) {
        let away = stamps.time_away(clock.now());
        let game = GameTime(
            saved
                .0
                .saturating_add(ticks(cfg, Rate::NORMAL, away.millis)),
        );
        (Self::new(game, clock), away)
    }

    pub fn rate(&self) -> Rate {
        self.rate
    }

    /// Game time now. Follows the monotonic reading, and the wall clock only where there is none (or after a
    /// reboot). A reading that would move game time backwards re-anchors instead.
    pub fn game_now(&mut self, cfg: &ClockConfig, clock: &dyn Clock) -> GameTime {
        let monotonic = match (self.anchor_mono, clock.monotonic()) {
            (Some(then), Some(now)) if self.anchor_boot == clock.boot_id() => {
                now.0.checked_sub(then.0)
            }
            _ => None,
        };
        let elapsed = monotonic.unwrap_or_else(|| {
            u64::try_from(clock.now().0.saturating_sub(self.anchor_wall.0)).unwrap_or(0)
        });
        let game = GameTime(
            self.anchor_game
                .0
                .saturating_add(ticks(cfg, self.rate, elapsed)),
        );
        if game < self.last {
            self.anchor(self.last, clock);
        } else {
            self.last = game;
        }
        self.last
    }

    /// Changes the speed of game time (a warp) from now on.
    pub fn set_rate(&mut self, cfg: &ClockConfig, clock: &dyn Clock, rate: Rate) {
        let now = self.game_now(cfg, clock);
        self.anchor(now, clock);
        self.rate = rate;
    }

    /// Earliest wall time at which game time reaches `t`, rounded up so that a wake-up is never early.
    pub fn wall_at(&self, cfg: &ClockConfig, t: GameTime) -> Timestamp {
        let span = u128::from(t.0.saturating_sub(self.anchor_game.0));
        let per_scale = u128::from(cfg.ticks_per_game_second) * u128::from(self.rate.0);
        if per_scale == 0 {
            return Timestamp(i64::MAX);
        }
        let millis = i64::try_from((span * SCALE).div_ceil(per_scale)).unwrap_or(i64::MAX);
        Timestamp(self.anchor_wall.0.saturating_add(millis))
    }

    fn anchor(&mut self, game: GameTime, clock: &dyn Clock) {
        *self = Self {
            rate: self.rate,
            ..Self::new(game, clock)
        };
    }
}
