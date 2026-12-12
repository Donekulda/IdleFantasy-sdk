//! The seeded generator and how independent streams are derived from one master seed.

use rand_core::Rng as _;
use rand_pcg::Pcg64Mcg;
use serde::{Deserialize, Serialize};

use super::Rng;

/// The seeded [`Rng`].
#[derive(Debug, Clone)]
pub struct SeededRng(Pcg64Mcg);

/// What a forked stream is for. The numbers are part of what a stored seed means: never renumber them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Domain {
    Session = 1,
    Settlement = 2,
    DailyQuests = 3,
    WeeklyQuests = 4,
    GuildDailies = 5,
    Mercenaries = 6,
    Inn = 7,
}

/// The `SplitMix64` output function.
fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

const GAMMA: u64 = 0x9e37_79b9_7f4a_7c15;

impl SeededRng {
    /// The stream `(seed, domain, counter)`. Streams do not depend on how many draws another one made.
    pub fn fork(seed: u64, domain: Domain, counter: u64) -> Self {
        let key =
            mix(mix(seed.wrapping_add(GAMMA)) ^ (domain as u64).wrapping_mul(GAMMA)) ^ counter;
        let low = mix(key.wrapping_add(GAMMA));
        let high = mix(key.wrapping_add(GAMMA.wrapping_mul(2)));
        Self(Pcg64Mcg::new((u128::from(high) << 64) | u128::from(low)))
    }
}

impl Rng for SeededRng {
    fn next_u64(&mut self) -> u64 {
        self.0.next_u64()
    }
}

/// The randomness stored in a save.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RngState {
    master_seed: u64,
    stream_counter: u64,
    /// Seed of the day streams when the host shares one between saves.
    pub world_seed: Option<u64>,
}

impl RngState {
    pub fn new(master_seed: u64) -> Self {
        Self {
            master_seed,
            stream_counter: 0,
            world_seed: None,
        }
    }

    pub fn master_seed(&self) -> u64 {
        self.master_seed
    }

    pub fn stream_counter(&self) -> u64 {
        self.stream_counter
    }

    /// The stream of the next session; each call takes a new one.
    pub fn session_stream(&mut self) -> SeededRng {
        let rng = SeededRng::fork(self.master_seed, Domain::Session, self.stream_counter);
        self.stream_counter += 1;
        rng
    }

    /// The stream that generates the set `domain` of `day`: the same all day, from the world seed when there is one.
    pub fn day_stream(&self, domain: Domain, day: u64) -> SeededRng {
        SeededRng::fork(self.world_seed.unwrap_or(self.master_seed), domain, day)
    }
}
