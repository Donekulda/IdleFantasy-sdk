//! Time: the wall clock port, the game clock on top of it and the save stamps (ADR 0008).
//!
//! Game time is a count of ticks that only moves forward. While the game is open it follows the monotonic reading;
//! the wall clock is compared only at load and wake-up ([`Heartbeat::resume`]). Scheduled work runs at cycle
//! boundaries ([`Scheduler`]). The SDK never reads a clock itself: the host passes a [`Clock`].

mod game;
mod schedule;
mod vars;

use serde::{Deserialize, Serialize};

pub use game::{ClockConfig, GameSpan, GameTime, Heartbeat, Rate};
pub use schedule::Scheduler;
pub use vars::{ClockCategory, ClockKind, ClockKinds, ClockVars};

/// Wall-clock time in milliseconds since the Unix epoch.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Timestamp(pub i64);

/// Milliseconds since boot, which the player cannot change.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Monotonic(pub u64);

/// The platform's time sources, injected by the host.
pub trait Clock {
    fn now(&self) -> Timestamp;
    /// `None` where the platform has no such reading.
    fn monotonic(&self) -> Option<Monotonic>;
    /// Changes with every boot (Android: `Settings.Global.BOOT_COUNT`).
    fn boot_id(&self) -> Option<u64>;
    /// Offset from UTC in seconds at `t`; only for the daily reset hour.
    fn utc_offset_at(&self, t: Timestamp) -> i32;
}

/// A clock that moves only when told to, for tests and developer tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FakeClock {
    pub wall: Timestamp,
    pub monotonic: Option<Monotonic>,
    pub boot_id: Option<u64>,
    pub utc_offset_seconds: i32,
}

impl FakeClock {
    pub fn new(wall: Timestamp) -> Self {
        Self {
            wall,
            monotonic: Some(Monotonic(0)),
            boot_id: Some(1),
            utc_offset_seconds: 0,
        }
    }

    /// Lets `millis` pass on both readings.
    pub fn advance(&mut self, millis: u64) {
        self.wall.0 = self.wall.0.saturating_add_unsigned(millis);
        if let Some(m) = &mut self.monotonic {
            m.0 = m.0.saturating_add(millis);
        }
    }

    /// Changes the wall clock only, as a user setting the device time does.
    pub fn set_wall(&mut self, wall: Timestamp) {
        self.wall = wall;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Timestamp {
        self.wall
    }

    fn monotonic(&self) -> Option<Monotonic> {
        self.monotonic
    }

    fn boot_id(&self) -> Option<u64> {
        self.boot_id
    }

    fn utc_offset_at(&self, _: Timestamp) -> i32 {
        self.utc_offset_seconds
    }
}

/// The wall times of the previous and the current save, stored in the save.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveStamps {
    pub previous: Timestamp,
    pub current: Timestamp,
}

impl SaveStamps {
    /// The stamps of a save created at `now`.
    pub fn new(now: Timestamp) -> Self {
        Self {
            previous: now,
            current: now,
        }
    }

    /// Records a save at `now`.
    pub fn stamp(&mut self, now: Timestamp) {
        self.previous = self.current;
        self.current = now;
    }

    /// Wall time passed since the last save. A clock earlier than that save gives zero and is flagged.
    pub fn time_away(&self, now: Timestamp) -> TimeAway {
        match u64::try_from(now.0.saturating_sub(self.current.0)) {
            Ok(millis) => TimeAway {
                millis,
                behind_millis: 0,
            },
            Err(_) => TimeAway {
                millis: 0,
                behind_millis: now.0.saturating_sub(self.current.0).unsigned_abs(),
            },
        }
    }
}

/// What [`SaveStamps::time_away`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeAway {
    pub millis: u64,
    /// How far the wall clock is before the last save; `integrity` takes this as a signal.
    pub behind_millis: u64,
}
