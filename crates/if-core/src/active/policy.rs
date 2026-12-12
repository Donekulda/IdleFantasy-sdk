//! The rules of everything active, and the one question they answer: may this happen?
//!
//! Default allow. A deny wins, unless it is overridable and some active allow matches.

use std::collections::BTreeSet;

use if_content::{
    Action, Content, ModifierKind, PolicyRule, RuleEffect, Selector, SourceClass, SourceItems, Tag,
};

use super::{ActiveSet, ActiveSourceId};
use crate::modifiers::{Modifier, ModifierSource, Provenance};

/// Why the engine itself refuses something, whatever content says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockReason {
    CombatSession,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    /// Rule number `rule` of `source`.
    Sphere {
        source: ActiveSourceId,
        rule: u16,
    },
    Locked(LockReason),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub allowed: bool,
    pub reason: Option<Reason>,
}

/// What an action is about to touch. Unset parts match only selectors that do not ask for them.
#[derive(Debug, Clone, Copy, Default)]
pub struct Subject<'a> {
    pub source: Option<SourceClass>,
    pub kind: Option<ModifierKind>,
    pub table: Option<&'a str>,
    pub key: Option<&'a str>,
    pub tags: &'a [Tag],
}

fn matches(selector: &Selector, s: &Subject<'_>) -> bool {
    let listed = |list: &[String]| s.key.is_some_and(|k| list.iter().any(|l| l == k));
    let source = selector.sources.is_empty()
        || s.source
            .and_then(|source| selector.sources.get(&source))
            .is_some_and(|items| match items {
                SourceItems::All(_) => true,
                SourceItems::Ids(ids) => listed(ids),
            });
    source
        && (selector.kinds.is_empty() || s.kind.is_some_and(|k| selector.kinds.contains(&k)))
        && selector.table.as_deref().is_none_or(|t| s.table == Some(t))
        && (selector.keys.is_empty() || listed(&selector.keys))
        && (selector.tags.is_empty() || selector.tags.iter().any(|t| s.tags.contains(t)))
        && !listed(&selector.except)
}

/// The rules of one version of the active set, in a fixed order: spheres by kind and id, then effects by start.
#[derive(Debug)]
pub struct Policy<'c> {
    rules: Vec<(ActiveSourceId, u16, &'c PolicyRule)>,
}

impl<'c> Policy<'c> {
    pub fn compile(set: &ActiveSet, content: &'c Content) -> Self {
        let mut spheres = Vec::new();
        let mut effects = Vec::new();
        for e in set.entries() {
            match &e.source {
                ActiveSourceId::Sphere(id) => spheres.push(id),
                ActiveSourceId::Effect(id) => effects.push((e.since, id)),
            }
        }
        spheres.sort_by_key(|id| (content.spheres.get(id.as_str()).map(|s| s.kind), *id));
        effects.sort();

        let mut rules = Vec::new();
        let mut add = |source: ActiveSourceId, list: &'c [PolicyRule]| {
            for (i, rule) in (0_u16..).zip(list) {
                rules.push((source.clone(), i, rule));
            }
        };
        let mut seen = BTreeSet::new();
        for id in spheres {
            // Depth first through `extends`; each sphere's rules count once.
            let mut todo = vec![id];
            while let Some(id) = todo.pop() {
                if seen.insert(id)
                    && let Some(data) = content.spheres.get(id.as_str())
                {
                    add(ActiveSourceId::Sphere(id.clone()), &data.rules);
                    todo.extend(&data.extends);
                }
            }
        }
        for (_, id) in effects {
            if let Some(data) = content.effects.get(id.as_str()) {
                add(ActiveSourceId::Effect(id.clone()), &data.rules);
            }
        }
        Self { rules }
    }

    pub fn decide(&self, action: Action, subject: &Subject<'_>) -> Decision {
        let mut overridable = None;
        let mut allow = None;
        for (source, rule, data) in &self.rules {
            if data.action != action || !matches(&data.selector, subject) {
                continue;
            }
            let reason = || Reason::Sphere {
                source: source.clone(),
                rule: *rule,
            };
            match data.effect {
                RuleEffect::Deny if !data.overridable => {
                    return Decision {
                        allowed: false,
                        reason: Some(reason()),
                    };
                }
                RuleEffect::Deny => {
                    overridable.get_or_insert_with(reason);
                }
                RuleEffect::Allow => {
                    allow.get_or_insert_with(reason);
                }
            }
        }
        match (overridable, allow) {
            (Some(deny), None) => Decision {
                allowed: false,
                reason: Some(deny),
            },
            (_, reason) => Decision {
                allowed: true,
                reason,
            },
        }
    }

    /// Whether the rules deny a modifier term.
    pub fn denies_modifier(&self, m: &Modifier) -> bool {
        let source = match m.source {
            ModifierSource::Boost2x => SourceClass::Boost2x,
            ModifierSource::PostPrestigeBoost => SourceClass::PostPrestigeBoost,
            ModifierSource::Blessing => SourceClass::Blessing,
            ModifierSource::Pet => SourceClass::Pet,
            ModifierSource::Prestige => SourceClass::Prestige,
            ModifierSource::Gear => SourceClass::Gear,
            ModifierSource::Sphere => SourceClass::Sphere,
            ModifierSource::Effect => SourceClass::Effect,
        };
        let key = match &m.provenance {
            Provenance::None => None,
            Provenance::Item(item) => Some(item.as_str()),
            Provenance::SetBonus { set, .. } => Some(set.as_str()),
            Provenance::Entry(id) => Some(id.as_str()),
        };
        let subject = Subject {
            source: Some(source),
            kind: Some(m.kind),
            key,
            ..Subject::default()
        };
        !self.decide(Action::ApplyModifier, &subject).allowed
    }
}
