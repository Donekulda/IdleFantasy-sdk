//! `spheres.json` and `effects.json`: where the player is, what runs on them, and the policy rules both carry
//! (ADR 0007).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{GearModifier, Key, ModifierKind, Tag};
use crate::id::SphereId;
use crate::requirement::Requirement;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SphereKind {
    GameMode,
    /// Exactly one realm is active at a time.
    Realm,
    Event,
}

/// How a sphere is entered. Calendar windows are not built yet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SphereActivation {
    ChosenAtStart,
    Travel {
        #[serde(default, skip_serializing_if = "Requirement::is_always")]
        requires: Requirement,
    },
    Always,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SphereData {
    /// Author-facing English, never shown to players.
    pub doc: String,
    pub kind: SphereKind,
    pub activation: SphereActivation,
    /// Rules and modifiers of these spheres apply too.
    #[serde(default)]
    pub extends: Vec<SphereId>,
    #[serde(default)]
    pub rules: Vec<PolicyRule>,
    #[serde(default)]
    pub modifiers: Vec<GearModifier>,
}

/// How long an effect lasts, in game time, charges or the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lasts {
    Seconds(u64),
    Minutes(u64),
    Hours(u64),
    Charges(u32),
    Session,
}

/// What applying an effect that is already active does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Refresh {
    #[default]
    Extend,
    Replace,
    Stack,
}

/// The modifier source class an effect's terms count as.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum EffectClass {
    #[serde(rename = "boost_2x")]
    Boost2x,
    #[serde(rename = "post_prestige_boost")]
    PostPrestigeBoost,
    #[serde(rename = "blessing")]
    Blessing,
    #[default]
    #[serde(rename = "effect")]
    Effect,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectData {
    /// Author-facing English, never shown to players.
    pub doc: String,
    pub lasts: Lasts,
    /// Effects of one group exclude each other beyond the group's limit.
    #[serde(default)]
    pub group: Option<Key>,
    #[serde(default)]
    pub refresh: Refresh,
    /// Highest count of a `stack` effect.
    #[serde(default)]
    pub stack_max: u32,
    #[serde(default)]
    pub modifier_source: EffectClass,
    #[serde(default)]
    pub modifiers: Vec<GearModifier>,
    #[serde(default)]
    pub rules: Vec<PolicyRule>,
    #[serde(default)]
    pub tags: Vec<Tag>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleEffect {
    Allow,
    Deny,
}

/// What a rule is about. Closed in code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    ApplyModifier,
    ApplyEffect,
    Buy,
    Sell,
    Trade,
    Earn,
    Enter,
    Travel,
    StartActivity,
    Equip,
    Unequip,
    UseItem,
    EditPouch,
    Hire,
    ChangeRace,
}

/// Where a modifier term comes from, as rules name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SourceClass {
    #[serde(rename = "boost_2x")]
    Boost2x,
    #[serde(rename = "post_prestige_boost")]
    PostPrestigeBoost,
    #[serde(rename = "blessing")]
    Blessing,
    #[serde(rename = "pet")]
    Pet,
    #[serde(rename = "prestige")]
    Prestige,
    #[serde(rename = "gear")]
    Gear,
    #[serde(rename = "sphere")]
    Sphere,
    #[serde(rename = "effect")]
    Effect,
}

/// The items of a source a rule covers: `"*"` for all, or a list of ids.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SourceItems {
    /// Must be `"*"`.
    All(String),
    Ids(Vec<Key>),
}

/// What a rule matches. Every empty part matches anything; the others must all match.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selector {
    #[serde(default)]
    pub sources: BTreeMap<SourceClass, SourceItems>,
    #[serde(default)]
    pub kinds: Vec<ModifierKind>,
    #[serde(default)]
    pub table: Option<Key>,
    #[serde(default)]
    pub keys: Vec<Key>,
    #[serde(default)]
    pub tags: Vec<Tag>,
    /// Ids left out of what the other parts match.
    #[serde(default)]
    pub except: Vec<Key>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PolicyRule {
    pub effect: RuleEffect,
    /// A deny that an `allow` may lift. A deny is final otherwise.
    #[serde(default)]
    pub overridable: bool,
    pub action: Action,
    #[serde(default)]
    pub selector: Selector,
}
