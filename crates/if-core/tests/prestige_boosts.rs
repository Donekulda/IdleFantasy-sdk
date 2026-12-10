//! Prestige tree maths over the shipped `prestige_paths.json`.

use std::collections::{BTreeMap, BTreeSet};

use if_content::{Content, PrestigeEffect, SkillId};
use if_core::skills::{PrestigeBoosts, PrestigeProgress, node_available_to_race, player_race};

struct Player {
    race: String,
    ironman: bool,
    prestige: BTreeMap<SkillId, u32>,
    earned: BTreeMap<SkillId, u32>,
    owned: BTreeMap<SkillId, BTreeSet<String>>,
}

impl Player {
    fn new() -> Self {
        Self {
            race: String::new(),
            ironman: false,
            prestige: BTreeMap::new(),
            earned: BTreeMap::new(),
            owned: BTreeMap::new(),
        }
    }

    fn prestiged(mut self, skill: &str, n: u32) -> Self {
        self.prestige.insert(skill.into(), n);
        self
    }

    fn earned(mut self, skill: &str, n: u32) -> Self {
        self.earned.insert(skill.into(), n);
        self
    }

    fn owns(mut self, skill: &str, ids: &[&str]) -> Self {
        self.owned
            .insert(skill.into(), ids.iter().map(|s| (*s).to_owned()).collect());
        self
    }

    fn progress(&self) -> PrestigeProgress<'_> {
        PrestigeProgress {
            race: &self.race,
            ironman: self.ironman,
            skill_prestige: &self.prestige,
            points_earned: &self.earned,
            owned_nodes: &self.owned,
        }
    }
}

fn boosts(c: &Content) -> PrestigeBoosts<'_> {
    PrestigeBoosts::new(&c.prestige_trees)
}

#[test]
fn race_is_lowercased_and_blank_is_human() {
    assert_eq!(player_race(""), "human");
    assert_eq!(player_race("   "), "human");
    assert_eq!(player_race("Dwarf"), "dwarf");
}

#[test]
fn auto_paths_follow_the_prestige_count_and_values_are_totals() {
    let c = Content::embedded().unwrap();
    let b = boosts(&c);
    let xp = |n| {
        let p = Player::new().prestiged("mining", n);
        b.effect_total(&p.progress(), "mining", PrestigeEffect::XpPct)
    };
    assert_eq!(xp(0), 0.0);
    assert_eq!(xp(3), 20.0); // the node's value, not 5 + 10 + 20
    assert_eq!(xp(5), 40.0);
    assert_eq!(xp(99), 40.0); // more prestiges than tiers
}

#[test]
fn bought_paths_need_the_node_and_paths_add_up() {
    let c = Content::embedded().unwrap();
    let b = boosts(&c);
    let p = Player::new().prestiged("mining", 3).owns(
        "mining",
        &["mining_yield_1", "mining_yield_3", "mining_gem_1"],
    );
    let pr = p.progress();
    assert_eq!(
        b.effect_total(&pr, "mining", PrestigeEffect::YieldPct),
        25.0
    );
    assert_eq!(
        b.effect_total(&pr, "mining", PrestigeEffect::BonusRollPct),
        50.0
    );
    assert_eq!(b.effect_total(&pr, "mining", PrestigeEffect::XpPct), 20.0);
    // no tree, no effect
    assert_eq!(b.effect_total(&pr, "no_skill", PrestigeEffect::XpPct), 0.0);
    assert!(b.active_nodes(&pr, "no_skill").is_empty());
    let all = b.effect_totals(&pr);
    assert_eq!(all["mining"][&PrestigeEffect::YieldPct], 25.0);
    assert!(!all.contains_key("no_skill"));
}

#[test]
fn spent_and_unspent_points_ignore_auto_ids() {
    let c = Content::embedded().unwrap();
    let b = boosts(&c);
    let p = Player::new().earned("mining", 10).owns(
        "mining",
        &[
            "mining_xp_1",
            "mining_yield_1",
            "mining_yield_3",
            "mining_gem_1",
        ],
    );
    let pr = p.progress();
    assert_eq!(b.spent_points(&pr, "mining"), 1 + 4 + 1); // mining_xp_1 is on an auto path
    assert_eq!(b.unspent_points(&pr, "mining"), 4);
    // spent above earned never goes negative
    let poor = Player::new()
        .earned("mining", 2)
        .owns("mining", &["mining_yield_3"]);
    assert_eq!(b.unspent_points(&poor.progress(), "mining"), 0);
    assert_eq!(b.spent_points(&Player::new().progress(), "mining"), 0);
}

#[test]
fn point_cap_counts_bought_paths_and_locks_by_race_for_ironmen() {
    let c = Content::embedded().unwrap();
    let tree = c.prestige_trees.get("mining");
    assert_eq!(PrestigeBoosts::point_cap(tree, "human", false), 25);
    assert_eq!(PrestigeBoosts::point_cap(tree, "human", true), 18); // no dwarf yield nodes
    assert_eq!(PrestigeBoosts::point_cap(tree, "dwarf", true), 14 + 6);
    assert_eq!(PrestigeBoosts::point_cap(None, "human", false), 0);
    assert_eq!(PrestigeBoosts::auto_tier_count(tree), 5);
    assert_eq!(PrestigeBoosts::auto_tier_count(None), 0);
}

#[test]
fn prestiging_has_a_reward_until_points_and_tiers_run_out() {
    let c = Content::embedded().unwrap();
    let b = boosts(&c);
    let reward = |p: &Player| b.has_reward(&p.progress(), "mining");
    assert!(reward(&Player::new()));
    assert!(reward(&Player::new().earned("mining", 24)));
    let maxed = Player::new().earned("mining", 25).prestiged("mining", 5);
    assert!(!reward(&maxed));
    // points exhausted but auto tiers left
    assert!(reward(
        &Player::new().earned("mining", 25).prestiged("mining", 4)
    ));
    // an ironman human reaches the cap sooner
    let mut iron = Player::new().earned("mining", 18).prestiged("mining", 5);
    iron.ironman = true;
    assert!(!reward(&iron));
    // a skill without a tree prestiges forever
    assert!(b.has_reward(&Player::new().progress(), "no_skill"));
}

#[test]
fn race_proficiencies_are_sorted_and_deduplicated() {
    let c = Content::embedded().unwrap();
    let map = boosts(&c).race_proficiencies();
    assert!(map["dwarf"].contains(&SkillId::from("mining")));
    assert!(map["dwarf"].windows(2).all(|w| w[0] < w[1]));
    let tree = c.prestige_trees.get("mining").unwrap();
    let dwarf_node = tree
        .paths
        .iter()
        .flat_map(|p| &p.nodes)
        .find(|n| n.races.is_some())
        .unwrap();
    assert!(node_available_to_race(
        dwarf_node,
        dwarf_node.races.as_ref().unwrap()[0].as_str()
    ));
    assert!(!node_available_to_race(dwarf_node, "nobody"));
}

#[test]
fn flow_adds_the_rate_per_full_interval_up_to_the_cap() {
    let c = Content::embedded().unwrap();
    let b = boosts(&c);
    let min = 60_000u64;
    let flow = |owned: &[&str], elapsed: u64| {
        let p = Player::new().owns("smithing", owned);
        b.flow_multiplier(&p.progress(), "smithing", elapsed)
    };
    // rate 3 (flow_3 is the total), interval 60 min: 2 full intervals -> +6%
    assert_eq!(flow(&["smithing_flow_3"], 120 * min), 1.06);
    assert_eq!(flow(&["smithing_flow_3"], 119 * min), 1.03); // truncated
    // interval shortened by 20 -> 40 min
    assert_eq!(
        flow(&["smithing_flow_3", "smithing_flow_5"], 80 * min),
        1.06
    );
    // capped at +100%
    assert_eq!(flow(&["smithing_flow_3"], 10_000 * min), 2.0);
    // no rate, no time
    assert_eq!(flow(&[], 120 * min), 1.0);
    assert_eq!(flow(&["smithing_flow_3"], 0), 1.0);
}

#[test]
fn the_shipped_content_has_no_cape_scaling_yet() {
    let c = Content::embedded().unwrap();
    let b = boosts(&c);
    let p = Player::new();
    assert!(b.cape_scaling_by_skill(&p.progress()).is_empty());
}
