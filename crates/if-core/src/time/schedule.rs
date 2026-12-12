//! Scheduled work: it runs at cycle boundaries only, and the clock jumps from one boundary with work to the next.

use std::collections::BTreeMap;

use super::{ClockConfig, GameTime};

/// Work ordered by due time, then by the order it was added. Derived from state and rebuilt on load, never saved.
#[derive(Debug, Clone)]
pub struct Scheduler<W> {
    queue: BTreeMap<(GameTime, u64), W>,
    added: u64,
}

impl<W> Default for Scheduler<W> {
    fn default() -> Self {
        Self {
            queue: BTreeMap::new(),
            added: 0,
        }
    }
}

impl<W> Scheduler<W> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, due: GameTime, work: W) {
        self.queue.insert((due, self.added), work);
        self.added += 1;
    }

    /// First cycle boundary at or after `due`.
    pub fn boundary(cfg: &ClockConfig, due: GameTime) -> GameTime {
        let cycle = cfg.cycle.0.max(1);
        GameTime(due.0.div_ceil(cycle).saturating_mul(cycle))
    }

    /// The next boundary that has work.
    pub fn next_boundary(&self, cfg: &ClockConfig) -> Option<GameTime> {
        self.queue
            .keys()
            .next()
            .map(|&(due, _)| Self::boundary(cfg, due))
    }

    /// Takes the earliest work whose boundary is not after `now`, with the exact time it was due.
    pub fn pop_due(&mut self, cfg: &ClockConfig, now: GameTime) -> Option<(GameTime, W)> {
        if self.next_boundary(cfg)? > now {
            return None;
        }
        self.queue.pop_first().map(|((due, _), work)| (due, work))
    }
}
