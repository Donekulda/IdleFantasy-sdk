//! Skill progression: the XP curve, levels and prestige.

pub mod prestige;
mod prestige_boosts;
pub mod xp;
mod xp_table;

pub use prestige_boosts::{
    ActiveNode, DEFAULT_RACE, FLOW_BASE_INTERVAL_MIN, FLOW_CAP_PCT, FLOW_MIN_INTERVAL_MIN,
    PrestigeBoosts, PrestigeProgress, node_available_to_race, player_race,
};
pub use xp::{Level, MAX_LEVEL};
