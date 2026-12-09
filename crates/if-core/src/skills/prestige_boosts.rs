//! Prestige tree maths (`PrestigeBoosts.kt`): what the nodes a player owns add up to.
//!
//! Pure functions of the content trees and a borrowed [`PrestigeProgress`]. The node `value` is the **total** at
//! that node, not an increment; independent paths of a tree stack additively.

use std::collections::{BTreeMap, BTreeSet};

use if_content::{KeyMap, PrestigeEffect, PrestigeNodeData, PrestigeSkillTreeData, SkillId};

/// The base interval of the flow state in minutes, and the floor the reduction cannot pass.
pub const FLOW_BASE_INTERVAL_MIN: f64 = 60.0;
pub const FLOW_MIN_INTERVAL_MIN: f64 = 10.0;
/// The most the flow state ever adds, in percent.
pub const FLOW_CAP_PCT: f64 = 100.0;

/// The race of a character that never chose one.
pub const DEFAULT_RACE: &str = "human";

/// The player state the maths reads. Borrowed, so nothing is copied from the engine's state.
#[derive(Debug, Clone, Copy)]
pub struct PrestigeProgress<'a> {
    /// The raw character race; [`player_race`] normalises it.
    pub race: &'a str,
    pub ironman: bool,
    /// How often each skill was prestiged.
    pub skill_prestige: &'a BTreeMap<SkillId, u32>,
    /// Prestige points earned per skill, over its lifetime.
    pub points_earned: &'a BTreeMap<SkillId, u32>,
    /// The bought nodes per skill.
    pub owned_nodes: &'a BTreeMap<SkillId, BTreeSet<String>>,
}

/// A node in effect and the path it sits on.
#[derive(Debug, Clone, Copy)]
pub struct ActiveNode<'c> {
    pub path_key: &'c str,
    pub node: &'c PrestigeNodeData,
}

/// Lowercased race, `human` when blank.
pub fn player_race(raw: &str) -> String {
    if raw.trim().is_empty() {
        DEFAULT_RACE.to_owned()
    } else {
        raw.to_lowercase()
    }
}

/// A node without `races` is open to everyone. Race locks gate **buying** only; a bought node stays active.
pub fn node_available_to_race(node: &PrestigeNodeData, race: &str) -> bool {
    node.races
        .as_ref()
        .is_none_or(|races| races.iter().any(|r| r == race))
}

/// The trees of a content with the maths over them.
#[derive(Debug, Clone, Copy)]
pub struct PrestigeBoosts<'c> {
    trees: &'c KeyMap<SkillId, PrestigeSkillTreeData>,
}

impl<'c> PrestigeBoosts<'c> {
    pub fn new(trees: &'c KeyMap<SkillId, PrestigeSkillTreeData>) -> Self {
        Self { trees }
    }

    pub fn tree(&self, skill: &str) -> Option<&'c PrestigeSkillTreeData> {
        self.trees.get(skill)
    }

    /// The nodes in effect for `skill`, path by path in file order. An auto path gives its first `prestige`
    /// nodes; a bought path the owned ones, in tree order. Prerequisites are checked when buying, not here.
    pub fn active_nodes(&self, p: &PrestigeProgress<'_>, skill: &str) -> Vec<ActiveNode<'c>> {
        let Some(tree) = self.tree(skill) else {
            return Vec::new();
        };
        let prestige = p.skill_prestige.get(skill).copied().unwrap_or(0) as usize;
        let owned = p.owned_nodes.get(skill);
        let mut out = Vec::new();
        for path in &tree.paths {
            let nodes = path.nodes.iter();
            if path.auto {
                out.extend(nodes.take(prestige).map(|node| ActiveNode {
                    path_key: &path.key,
                    node,
                }));
            } else if let Some(owned) = owned {
                out.extend(
                    nodes
                        .filter(|n| owned.contains(&n.id))
                        .map(|node| ActiveNode {
                            path_key: &path.key,
                            node,
                        }),
                );
            }
        }
        out
    }

    /// The total of `effect`: per path the largest value of its active nodes, summed over the paths. 0 when
    /// nothing applies.
    pub fn effect_total(
        &self,
        p: &PrestigeProgress<'_>,
        skill: &str,
        effect: PrestigeEffect,
    ) -> f64 {
        Self::total(&self.active_nodes(p, skill), effect)
    }

    fn total(active: &[ActiveNode<'_>], effect: PrestigeEffect) -> f64 {
        let mut per_path: Vec<(&str, f64)> = Vec::new();
        for a in active.iter().filter(|a| a.node.effect == effect) {
            match per_path.iter_mut().find(|(k, _)| *k == a.path_key) {
                Some((_, best)) => *best = best.max(a.node.value),
                None => per_path.push((a.path_key, a.node.value)),
            }
        }
        per_path.iter().map(|(_, v)| v).sum()
    }

    /// Every effect of every skill with active nodes, in one pass (one crossing for a Bonuses screen).
    pub fn effect_totals(
        &self,
        p: &PrestigeProgress<'_>,
    ) -> BTreeMap<SkillId, BTreeMap<PrestigeEffect, f64>> {
        let mut out = BTreeMap::new();
        for skill in self.trees.keys() {
            let active = self.active_nodes(p, skill.as_str());
            let effects: BTreeSet<PrestigeEffect> = active.iter().map(|a| a.node.effect).collect();
            if !effects.is_empty() {
                out.insert(
                    skill.clone(),
                    effects
                        .into_iter()
                        .map(|e| (e, Self::total(&active, e)))
                        .collect(),
                );
            }
        }
        out
    }

    /// The cost of the owned nodes of bought paths. Owned ids on auto paths are ignored, which refunds legacy
    /// purchases of the automatic tiers.
    pub fn spent_points(&self, p: &PrestigeProgress<'_>, skill: &str) -> u32 {
        let (Some(tree), Some(owned)) = (self.tree(skill), p.owned_nodes.get(skill)) else {
            return 0;
        };
        tree.paths
            .iter()
            .filter(|path| !path.auto)
            .flat_map(|path| &path.nodes)
            .filter(|n| owned.contains(&n.id))
            .map(|n| n.cost)
            .fold(0, u32::saturating_add)
    }

    pub fn unspent_points(&self, p: &PrestigeProgress<'_>, skill: &str) -> u32 {
        let earned = p.points_earned.get(skill).copied().unwrap_or(0);
        earned.saturating_sub(self.spent_points(p, skill))
    }

    /// Race key to the skills that have a node locked to it, both sorted.
    pub fn race_proficiencies(&self) -> BTreeMap<String, Vec<SkillId>> {
        let mut out: BTreeMap<String, BTreeSet<SkillId>> = BTreeMap::new();
        for (skill, tree) in self.trees {
            for node in tree.paths.iter().flat_map(|p| &p.nodes) {
                for race in node.races.iter().flatten() {
                    out.entry(race.clone()).or_default().insert(skill.clone());
                }
            }
        }
        out.into_iter()
            .map(|(race, skills)| (race, skills.into_iter().collect()))
            .collect()
    }

    /// The most points a skill can ever spend: the cost of every node of every bought path. For an ironman
    /// (`race_locked`) only the nodes open to `race`. No tree: 0.
    pub fn point_cap(tree: Option<&PrestigeSkillTreeData>, race: &str, race_locked: bool) -> u32 {
        tree.map_or(0, |t| {
            t.paths
                .iter()
                .filter(|p| !p.auto)
                .flat_map(|p| &p.nodes)
                .filter(|n| !race_locked || node_available_to_race(n, race))
                .map(|n| n.cost)
                .fold(0, u32::saturating_add)
        })
    }

    /// The longest automatic path.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a path has a handful of nodes"
    )]
    pub fn auto_tier_count(tree: Option<&PrestigeSkillTreeData>) -> u32 {
        tree.map_or(0, |t| {
            t.paths
                .iter()
                .filter(|p| p.auto)
                .map(|p| p.nodes.len() as u32)
                .max()
                .unwrap_or(0)
        })
    }

    /// Whether prestiging `skill` still earns anything. A skill without a tree keeps unlimited prestige.
    pub fn has_reward(&self, p: &PrestigeProgress<'_>, skill: &str) -> bool {
        let Some(tree) = self.tree(skill) else {
            return true;
        };
        let cap = Self::point_cap(Some(tree), &player_race(p.race), p.ironman);
        let earned = p.points_earned.get(skill).copied().unwrap_or(0);
        let prestige = p.skill_prestige.get(skill).copied().unwrap_or(0);
        (cap > 0 && earned < cap) || prestige < Self::auto_tier_count(Some(tree))
    }

    /// Per skill the cape scaling (whole numbers), kept only above 1.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Kotlin parity: the saturating `as u32` stands in for `toInt()`"
    )]
    pub fn cape_scaling_by_skill(&self, p: &PrestigeProgress<'_>) -> BTreeMap<SkillId, u32> {
        self.trees
            .keys()
            .map(|skill| {
                let v = self.effect_total(p, skill.as_str(), PrestigeEffect::CapeScaling);
                (skill.clone(), v as u32) // truncates, saturates, NaN is 0
            })
            .filter(|(_, v)| *v > 1)
            .collect()
    }

    /// The flow-state yield multiplier after `elapsed_ms` of an uninterrupted streak: each full interval adds
    /// `flow_rate` percent, up to [`FLOW_CAP_PCT`].
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Kotlin parity: `toDouble()` of the elapsed time and the saturating `toInt()` of the interval count"
    )]
    pub fn flow_multiplier(&self, p: &PrestigeProgress<'_>, skill: &str, elapsed_ms: u64) -> f64 {
        let rate = self.effect_total(p, skill, PrestigeEffect::FlowRate);
        if rate <= 0.0 || elapsed_ms == 0 {
            return 1.0;
        }
        let reduction = self.effect_total(p, skill, PrestigeEffect::FlowIntervalReduction);
        let interval = (FLOW_BASE_INTERVAL_MIN - reduction).max(FLOW_MIN_INTERVAL_MIN);
        let intervals = (elapsed_ms as f64 / 60_000.0 / interval) as u32;
        let pct = (f64::from(intervals) * rate).min(FLOW_CAP_PCT);
        1.0 + pct / 100.0
    }
}
