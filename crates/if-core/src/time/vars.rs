//! The clock's settings: read from `variables.json`, with the defaults under the same names.

use if_content::Content;
use serde::{Deserialize, Serialize};

use super::{ClockConfig, GameSpan};

/// Which clock a reward-limiting category follows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClockKind {
    Game,
    /// The wall clock, as Android.
    #[default]
    Real,
}

/// The categories that choose their own [`ClockKind`]. Sessions and effects always use game time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockCategory {
    DailyQuests,
    GuildDailies,
    WeeklyQuests,
    SeasonalBountyRefresh,
    BountyRefillCooldown,
    DailyLimits,
    PurchaseLimits,
    EventWindows,
}

/// One [`ClockKind`] per category, from the `clock_<category>` string variables.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClockKinds {
    pub daily_quests: ClockKind,
    pub guild_dailies: ClockKind,
    pub weekly_quests: ClockKind,
    pub seasonal_bounty_refresh: ClockKind,
    pub bounty_refill_cooldown: ClockKind,
    pub daily_limits: ClockKind,
    pub purchase_limits: ClockKind,
    pub event_windows: ClockKind,
}

impl ClockKinds {
    fn from_content(content: &Content) -> Self {
        let kind = |name| match content.text(name) {
            Some("game") => ClockKind::Game,
            _ => ClockKind::Real,
        };
        Self {
            daily_quests: kind("clock_daily_quests"),
            guild_dailies: kind("clock_guild_dailies"),
            weekly_quests: kind("clock_weekly_quests"),
            seasonal_bounty_refresh: kind("clock_seasonal_bounty_refresh"),
            bounty_refill_cooldown: kind("clock_bounty_refill_cooldown"),
            daily_limits: kind("clock_daily_limits"),
            purchase_limits: kind("clock_purchase_limits"),
            event_windows: kind("clock_event_windows"),
        }
    }

    pub fn of(&self, category: ClockCategory) -> ClockKind {
        match category {
            ClockCategory::DailyQuests => self.daily_quests,
            ClockCategory::GuildDailies => self.guild_dailies,
            ClockCategory::WeeklyQuests => self.weekly_quests,
            ClockCategory::SeasonalBountyRefresh => self.seasonal_bounty_refresh,
            ClockCategory::BountyRefillCooldown => self.bounty_refill_cooldown,
            ClockCategory::DailyLimits => self.daily_limits,
            ClockCategory::PurchaseLimits => self.purchase_limits,
            ClockCategory::EventWindows => self.event_windows,
        }
    }
}

/// Clock settings of a new save. The offline settings are read by settlement, which is not built yet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClockVars {
    pub ticks_per_game_second: u32,
    pub cycle_seconds: u32,
    /// Base share of the normal rates paid for time away.
    pub offline_efficiency: f64,
    /// Longest paid span in game minutes; unset means no cap.
    pub offline_cap: Option<u32>,
    /// Whether the last activity goes on after the queue ends.
    pub continue_last: bool,
    pub kinds: ClockKinds,
}

impl Default for ClockVars {
    fn default() -> Self {
        Self {
            ticks_per_game_second: 10,
            cycle_seconds: 60,
            offline_efficiency: 1.0,
            offline_cap: None,
            continue_last: false,
            kinds: ClockKinds::default(),
        }
    }
}

impl ClockVars {
    /// The defaults with every variable that `content` defines. Content validation rejects unusable values.
    pub fn from_content(content: &Content) -> Self {
        let d = Self::default();
        let whole = |name| content.variable(name).and_then(to_count);
        Self {
            ticks_per_game_second: whole("ticks_per_game_second")
                .unwrap_or(d.ticks_per_game_second),
            cycle_seconds: whole("cycle_seconds").unwrap_or(d.cycle_seconds),
            offline_efficiency: content
                .variable("offline_efficiency")
                .unwrap_or(d.offline_efficiency),
            offline_cap: whole("offline_cap"),
            kinds: ClockKinds::from_content(content),
            ..d
        }
    }

    pub fn config(&self) -> ClockConfig {
        ClockConfig {
            ticks_per_game_second: self.ticks_per_game_second,
            cycle: GameSpan(u64::from(self.cycle_seconds) * u64::from(self.ticks_per_game_second)),
        }
    }
}

/// A positive whole number, or `None`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "range and fraction are checked first"
)]
fn to_count(n: f64) -> Option<u32> {
    (n >= 1.0 && n <= f64::from(u32::MAX) && n.fract() == 0.0).then_some(n as u32)
}
