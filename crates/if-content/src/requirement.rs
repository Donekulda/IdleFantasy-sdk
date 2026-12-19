//! [`Requirement`]: the expression that gates a content entry (ADR 0002, *Requirements*).
//!
//! JSON form: every node is an object with exactly one key naming the operator or leaf; a bare array is `and`;
//! `[]` (the default) is always met.
//!
//! ```json
//! { "or": [
//!     { "skill_level": { "skill": "mining", "level": 30 } },
//!     [ { "entry": { "table": "quests", "key": "mining_3" } }, { "not": { "flag": "cursed" } } ],
//!     { "at_least": { "n": 2, "of": [ { "total_level": 100 }, { "combat_level": 40 }, { "flag": "vip" } ] } }
//! ] }
//! ```

use std::fmt;

use serde::de::{self, Deserialize, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::ser::{Serialize, SerializeMap, Serializer};

use crate::schema::{GuildId, Key, SkillId};
use crate::table::Table;

/// A boolean expression over player state. Operators short-circuit when evaluated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Requirement {
    /// Every operand is met; `and([])` is always met (the default).
    And(Vec<Requirement>),
    /// At least one operand is met; `or([])` is never met.
    Or(Vec<Requirement>),
    Not(Box<Requirement>),
    /// Not every operand is met.
    Nand(Vec<Requirement>),
    /// No operand is met.
    Nor(Vec<Requirement>),
    /// Exactly one operand is met (not odd parity).
    Xor(Vec<Requirement>),
    /// At least `n` operands are met.
    AtLeast {
        n: u32,
        of: Vec<Requirement>,
    },
    /// At most `n` operands are met.
    AtMost {
        n: u32,
        of: Vec<Requirement>,
    },
    /// The skill's level is at least `level`.
    SkillLevel {
        skill: SkillId,
        level: u32,
    },
    /// The sum of all skill levels is at least this.
    TotalLevel(u32),
    /// The combat level is at least this.
    CombatLevel(u32),
    /// The guild's level is at least `level`. Guild keys are skill keys and combat guild keys.
    GuildLevel {
        guild: GuildId,
        level: u32,
    },
    /// The player state carries this flag (story progress, a one-off event, ...).
    Flag(Key),
    /// The player "has" this entry; what that means depends on the table (a quest completed, a dungeon
    /// unlocked, a building built, ...), see [`RequirementState::has_entry`].
    Entry {
        table: Table,
        key: Key,
    },
    /// At least this many pet arena badges (defeated trainers).
    Badges(u32),
}

impl Default for Requirement {
    fn default() -> Self {
        Self::And(Vec::new())
    }
}

/// The player state a [`Requirement`] is evaluated against. Implemented by the engine (Phase 3) and by tests.
pub trait RequirementState {
    fn skill_level(&self, skill: &SkillId) -> u32;
    fn total_level(&self) -> u32;
    fn combat_level(&self) -> u32;
    fn guild_level(&self, guild: &GuildId) -> u32;
    fn has_flag(&self, flag: &str) -> bool;
    fn has_entry(&self, table: Table, key: &str) -> bool;
    fn badges(&self) -> u32;
}

/// The result of [`Requirement::explain`]: every node with its outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Explanation {
    /// The node without its operands (`and`, `at_least 2`, `skill_level mining >= 30`).
    pub node: String,
    pub passed: bool,
    pub children: Vec<Explanation>,
}

impl Requirement {
    /// Always met: `and([])`.
    pub fn always() -> Self {
        Self::default()
    }

    /// Whether this is `and([])`, the requirement that is always met.
    pub fn is_always(&self) -> bool {
        matches!(self, Self::And(list) if list.is_empty())
    }

    /// `and` of `self` and `more`, flattening nested `and`s and dropping always-met operands.
    #[must_use]
    pub fn and(self, more: impl IntoIterator<Item = Requirement>) -> Self {
        let mut all = Vec::new();
        for r in std::iter::once(self).chain(more) {
            match r {
                Self::And(list) => all.extend(list.into_iter().filter(|r| !r.is_always())),
                other => all.push(other),
            }
        }
        if all.len() == 1 {
            all.pop().unwrap_or_default()
        } else {
            Self::And(all)
        }
    }

    pub fn evaluate(&self, state: &impl RequirementState) -> bool {
        self.eval(state)
    }

    fn eval<S: RequirementState>(&self, s: &S) -> bool {
        match self {
            Self::And(list) => list.iter().all(|r| r.eval(s)),
            Self::Or(list) => list.iter().any(|r| r.eval(s)),
            Self::Not(r) => !r.eval(s),
            Self::Nand(list) => !list.iter().all(|r| r.eval(s)),
            Self::Nor(list) => !list.iter().any(|r| r.eval(s)),
            Self::Xor(list) => {
                let mut met = list.iter().filter(|r| r.eval(s));
                met.next().is_some() && met.next().is_none()
            }
            Self::AtLeast { n, of } => {
                *n == 0
                    || of
                        .iter()
                        .filter(|r| r.eval(s))
                        .nth(*n as usize - 1)
                        .is_some()
            }
            Self::AtMost { n, of } => of.iter().filter(|r| r.eval(s)).nth(*n as usize).is_none(),
            Self::SkillLevel { skill, level } => s.skill_level(skill) >= *level,
            Self::TotalLevel(level) => s.total_level() >= *level,
            Self::CombatLevel(level) => s.combat_level() >= *level,
            Self::GuildLevel { guild, level } => s.guild_level(guild) >= *level,
            Self::Flag(flag) => s.has_flag(flag),
            Self::Entry { table, key } => s.has_entry(*table, key),
            Self::Badges(n) => s.badges() >= *n,
        }
    }

    /// Evaluates every node (no short-circuit) and returns the tree with each outcome, e.g. to show a
    /// player why something is locked. Computed only on request.
    pub fn explain(&self, state: &impl RequirementState) -> Explanation {
        let children: Vec<Explanation> = self.operands().iter().map(|r| r.explain(state)).collect();
        Explanation {
            node: self.summary(),
            passed: self.evaluate(state),
            children,
        }
    }

    /// The direct operands of an operator; empty for a leaf.
    pub fn operands(&self) -> &[Requirement] {
        match self {
            Self::And(list)
            | Self::Or(list)
            | Self::Nand(list)
            | Self::Nor(list)
            | Self::Xor(list)
            | Self::AtLeast { of: list, .. }
            | Self::AtMost { of: list, .. } => list,
            Self::Not(r) => std::slice::from_ref(r),
            _ => &[],
        }
    }

    /// Calls `f` for every node, depth first.
    pub fn visit(&self, f: &mut impl FnMut(&Requirement)) {
        f(self);
        for r in self.operands() {
            r.visit(f);
        }
    }

    /// The JSON key of this node.
    pub fn tag(&self) -> &'static str {
        match self {
            Self::And(_) => "and",
            Self::Or(_) => "or",
            Self::Not(_) => "not",
            Self::Nand(_) => "nand",
            Self::Nor(_) => "nor",
            Self::Xor(_) => "xor",
            Self::AtLeast { .. } => "at_least",
            Self::AtMost { .. } => "at_most",
            Self::SkillLevel { .. } => "skill_level",
            Self::TotalLevel(_) => "total_level",
            Self::CombatLevel(_) => "combat_level",
            Self::GuildLevel { .. } => "guild_level",
            Self::Flag(_) => "flag",
            Self::Entry { .. } => "entry",
            Self::Badges(_) => "badges",
        }
    }

    fn summary(&self) -> String {
        let tag = self.tag();
        match self {
            Self::AtLeast { n, .. } | Self::AtMost { n, .. } => format!("{tag} {n}"),
            Self::SkillLevel { skill, level } => format!("{tag} {skill} >= {level}"),
            Self::GuildLevel { guild, level } => format!("{tag} {guild} >= {level}"),
            Self::TotalLevel(n) | Self::CombatLevel(n) | Self::Badges(n) => format!("{tag} >= {n}"),
            Self::Flag(flag) => format!("{tag} {flag}"),
            Self::Entry { table, key } => format!("{tag} {table}/{key}"),
            _ => tag.to_owned(),
        }
    }
}

const TAGS: &[&str] = &[
    "and",
    "or",
    "not",
    "nand",
    "nor",
    "xor",
    "at_least",
    "at_most",
    "skill_level",
    "total_level",
    "combat_level",
    "guild_level",
    "flag",
    "entry",
    "badges",
];

#[derive(serde::Deserialize)]
struct ThresholdJson {
    n: u32,
    of: Vec<Requirement>,
}

#[derive(serde::Deserialize)]
struct SkillLevelJson {
    skill: SkillId,
    level: u32,
}

#[derive(serde::Deserialize)]
struct GuildLevelJson {
    guild: GuildId,
    level: u32,
}

#[derive(serde::Deserialize)]
struct EntryJson {
    table: Table,
    #[serde(deserialize_with = "crate::id::read_key")]
    key: Key,
}

impl<'de> Deserialize<'de> for Requirement {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Node;

        impl<'de> Visitor<'de> for Node {
            type Value = Requirement;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(
                    "a requirement: a list (`and`) or an object with one operator or leaf key",
                )
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Requirement, A::Error> {
                let mut list = Vec::new();
                while let Some(r) = seq.next_element()? {
                    list.push(r);
                }
                Ok(Requirement::And(list))
            }

            #[allow(clippy::enum_glob_use, reason = "one arm per requirement tag")]
            #[expect(clippy::items_after_statements, reason = "one arm per requirement tag")]
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Requirement, A::Error> {
                let Some(tag) = map.next_key::<String>()? else {
                    return Err(de::Error::custom(
                        "an empty object is not a requirement (use `[]` for none)",
                    ));
                };
                use Requirement::*;
                let node = match tag.as_str() {
                    "and" => And(map.next_value()?),
                    "or" => Or(map.next_value()?),
                    "not" => Not(Box::new(map.next_value()?)),
                    "nand" => Nand(map.next_value()?),
                    "nor" => Nor(map.next_value()?),
                    "xor" => Xor(map.next_value()?),
                    "at_least" => {
                        let ThresholdJson { n, of } = map.next_value()?;
                        AtLeast { n, of }
                    }
                    "at_most" => {
                        let ThresholdJson { n, of } = map.next_value()?;
                        AtMost { n, of }
                    }
                    "skill_level" => {
                        let SkillLevelJson { skill, level } = map.next_value()?;
                        SkillLevel { skill, level }
                    }
                    "total_level" => TotalLevel(map.next_value()?),
                    "combat_level" => CombatLevel(map.next_value()?),
                    "guild_level" => {
                        let GuildLevelJson { guild, level } = map.next_value()?;
                        GuildLevel { guild, level }
                    }
                    "flag" => Flag(map.next_value()?),
                    "entry" => {
                        let EntryJson { table, key } = map.next_value()?;
                        Entry { table, key }
                    }
                    "badges" => Badges(map.next_value()?),
                    other => return Err(de::Error::unknown_variant(other, TAGS)),
                };
                if let Some(extra) = map.next_key::<String>()? {
                    map.next_value::<IgnoredAny>()?;
                    return Err(de::Error::custom(format!(
                        "a requirement node has exactly one key, found `{tag}` and `{extra}` (wrap them in a list for `and`)"
                    )));
                }
                Ok(node)
            }
        }

        deserializer.deserialize_any(Node)
    }
}

impl Serialize for Requirement {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if let Self::And(list) = self {
            return list.serialize(serializer);
        }
        let mut map = serializer.serialize_map(Some(1))?;
        let tag = self.tag();
        match self {
            Self::And(_) => unreachable!("serialized as a list above"),
            Self::Or(l) | Self::Nand(l) | Self::Nor(l) | Self::Xor(l) => {
                map.serialize_entry(tag, l)?;
            }
            Self::Not(r) => map.serialize_entry(tag, r)?,
            Self::AtLeast { n, of } | Self::AtMost { n, of } => {
                map.serialize_entry(tag, &ThresholdRef { n: *n, of })?;
            }
            Self::SkillLevel { skill, level } => {
                map.serialize_entry(tag, &LevelRef("skill", skill.as_str(), *level))?;
            }
            Self::GuildLevel { guild, level } => {
                map.serialize_entry(tag, &LevelRef("guild", guild.as_str(), *level))?;
            }
            Self::TotalLevel(n) | Self::CombatLevel(n) | Self::Badges(n) => {
                map.serialize_entry(tag, n)?;
            }
            Self::Flag(flag) => map.serialize_entry(tag, flag)?,
            Self::Entry { table, key } => {
                map.serialize_entry(tag, &EntryRefOut { table: *table, key })?;
            }
        }
        map.end()
    }
}

#[derive(serde::Serialize)]
struct ThresholdRef<'a> {
    n: u32,
    of: &'a [Requirement],
}

#[derive(serde::Serialize)]
struct EntryRefOut<'a> {
    table: Table,
    key: &'a str,
}

/// `{ "<name>": key, "level": level }`.
struct LevelRef<'a>(&'static str, &'a str, u32);

impl Serialize for LevelRef<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry(self.0, self.1)?;
        map.serialize_entry("level", &self.2)?;
        map.end()
    }
}
