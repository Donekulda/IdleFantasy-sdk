//! Whether a save can be trusted (ADR 0010). Every ingress reports here: load, import, later a server sync.
//!
//! Built so far: the verdict and the clock signal, each check switched by a variable. The save signature verifier
//! comes with persistence. A signal changes no verdict yet.

use if_content::Content;
use serde::{Deserialize, Serialize};

use crate::time::TimeAway;

/// Which anti-cheat checks run, from content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AntiCheat {
    /// `anticheat_enabled`: with it off, no check reports anything.
    pub enabled: bool,
    /// `clock_trust_enabled`.
    pub clock_trust: bool,
    /// `clock_skew_tolerance_seconds`.
    pub clock_tolerance_seconds: u32,
}

impl Default for AntiCheat {
    fn default() -> Self {
        Self {
            enabled: true,
            clock_trust: true,
            clock_tolerance_seconds: 120,
        }
    }
}

impl AntiCheat {
    /// The defaults with every variable that `content` defines.
    pub fn from_content(content: &Content) -> Self {
        let d = Self::default();
        Self {
            enabled: content.flag("anticheat_enabled").unwrap_or(d.enabled),
            clock_trust: content.flag("clock_trust_enabled").unwrap_or(d.clock_trust),
            clock_tolerance_seconds: crate::count(content, "clock_skew_tolerance_seconds")
                .unwrap_or(d.clock_tolerance_seconds),
        }
    }
}

/// The judgement on a save.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Verified,
    /// It could not be checked, for example a signature this version does not understand.
    Unverified,
    Tampered,
}

impl Verdict {
    /// Only a verified save keeps Ironman.
    pub fn keeps_ironman(self) -> bool {
        self == Self::Verified
    }
}

/// Something suspicious that was seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// The wall clock is earlier than the last save.
    ClockWentBack,
}

/// The signal carried by a measured time away, if the check is on and the clock is further back than tolerated.
pub fn clock_signal(away: TimeAway, checks: &AntiCheat) -> Option<Signal> {
    let tolerated = u64::from(checks.clock_tolerance_seconds) * 1_000;
    (checks.enabled && checks.clock_trust && away.behind_millis > tolerated).then(|| {
        log::warn!("the wall clock is earlier than the last save");
        Signal::ClockWentBack
    })
}
