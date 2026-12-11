//! Whether a save can be trusted (ADR 0010). Every ingress reports here: load, import, later a server sync.
//!
//! Built so far: the verdict and the clock signal. The save signature verifier comes with persistence. Whether
//! `clock_trust` binds every game mode or only Ironman is open, so a signal changes no verdict yet.

use crate::time::TimeAway;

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

/// The signal carried by a measured time away, if any.
pub fn clock_signal(away: TimeAway) -> Option<Signal> {
    away.clock_went_back.then(|| {
        log::warn!("the wall clock is earlier than the last save");
        Signal::ClockWentBack
    })
}
