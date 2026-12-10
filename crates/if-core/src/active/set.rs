//! The active set: which spheres and effects the player is in, since when and until when.

use if_content::{
    Content, EffectClass, EffectData, EffectId, Key, Lasts, ModifierKind, Refresh,
    RequirementState, SphereActivation, SphereId, SphereKind,
};
use serde::{Deserialize, Serialize};

use super::{ActiveError, Policy, Subject};
use crate::modifiers::{Modifier, ModifierScope, ModifierSource, Provenance, term};
use crate::time::{ClockConfig, GameSpan, GameTime, Scheduler};

/// The group whose limit is the variable `blessing_limit`; every other group allows one effect.
const BLESSING_GROUP: &str = "blessing";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActiveSourceId {
    Sphere(SphereId),
    Effect(EffectId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Until {
    At(GameTime),
    SessionEnd,
    Charges(u32),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveEntry {
    pub source: ActiveSourceId,
    pub since: GameTime,
    /// `None` never ends by itself.
    pub until: Option<Until>,
    pub param: Option<Key>,
    pub stacks: u32,
}

impl ActiveEntry {
    fn new(source: ActiveSourceId, since: GameTime) -> Self {
        Self {
            source,
            since,
            until: None,
            param: None,
            stacks: 1,
        }
    }
}

/// Who applies an effect. Only the player's explicit choice may replace another one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Applier {
    Player {
        replace: Option<EffectId>,
    },
    /// The queue, auto use and grants.
    Auto,
}

/// What an apply did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Applied {
    Started,
    /// The same effect was already active and was refreshed.
    Refreshed,
    Replaced(EffectId),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveSet {
    entries: Vec<ActiveEntry>,
    version: u64,
}

fn span(lasts: Lasts, clock: &ClockConfig) -> Option<GameSpan> {
    let seconds = match lasts {
        Lasts::Seconds(n) => n,
        Lasts::Minutes(n) => n.saturating_mul(60),
        Lasts::Hours(n) => n.saturating_mul(3_600),
        Lasts::Charges(_) | Lasts::Session => return None,
    };
    Some(GameSpan(
        seconds.saturating_mul(u64::from(clock.ticks_per_game_second)),
    ))
}

fn first_until(lasts: Lasts, now: GameTime, clock: &ClockConfig) -> Until {
    match (span(lasts, clock), lasts) {
        (Some(span), _) => Until::At(GameTime(now.0.saturating_add(span.0))),
        (None, Lasts::Charges(n)) => Until::Charges(n),
        (None, _) => Until::SessionEnd,
    }
}

impl ActiveSet {
    /// A new game: the standard mode on the mainland.
    pub(crate) fn new_game() -> Self {
        let sphere = |id: &str| {
            ActiveEntry::new(
                ActiveSourceId::Sphere(SphereId::from(id)),
                GameTime::default(),
            )
        };
        Self {
            entries: vec![sphere("standard"), sphere("mainland")],
            version: 0,
        }
    }

    pub fn entries(&self) -> &[ActiveEntry] {
        &self.entries
    }

    pub fn get(&self, source: &ActiveSourceId) -> Option<&ActiveEntry> {
        self.entries.iter().find(|e| &e.source == source)
    }

    /// Bumped once per change; policies compiled for an older version are stale.
    pub fn version(&self) -> u64 {
        self.version
    }

    pub(crate) fn enter(
        &mut self,
        content: &Content,
        id: &SphereId,
        now: GameTime,
        state: &impl RequirementState,
    ) -> Result<(), ActiveError> {
        let data = content
            .spheres
            .get(id.as_str())
            .ok_or_else(|| ActiveError::UnknownSphere(id.clone()))?;
        if data.kind == SphereKind::GameMode {
            return Err(ActiveError::GameModeFixed);
        }
        if let SphereActivation::Travel { requires } = &data.activation
            && !requires.evaluate(state)
        {
            return Err(ActiveError::RequirementNotMet {
                sphere: id.clone(),
                explanation: requires.explain(state),
            });
        }
        let source = ActiveSourceId::Sphere(id.clone());
        if self.get(&source).is_some() {
            return Ok(());
        }
        if data.kind == SphereKind::Realm {
            self.entries.retain(|e| match &e.source {
                ActiveSourceId::Sphere(s) => content
                    .spheres
                    .get(s.as_str())
                    .is_none_or(|d| d.kind != SphereKind::Realm),
                ActiveSourceId::Effect(_) => true,
            });
        }
        self.entries.push(ActiveEntry::new(source, now));
        self.version += 1;
        Ok(())
    }

    /// Active effects of `group`, in the order they started.
    fn group(&self, content: &Content, group: &str) -> Vec<EffectId> {
        self.entries
            .iter()
            .filter_map(|e| match &e.source {
                ActiveSourceId::Effect(id) => Some(id),
                ActiveSourceId::Sphere(_) => None,
            })
            .filter(|id| {
                content
                    .effects
                    .get(id.as_str())
                    .is_some_and(|d| d.group.as_deref() == Some(group))
            })
            .cloned()
            .collect()
    }

    pub(crate) fn apply(
        &mut self,
        content: &Content,
        id: &EffectId,
        now: GameTime,
        clock: &ClockConfig,
        param: Option<Key>,
        by: Applier,
    ) -> Result<Applied, ActiveError> {
        let data: &EffectData = content
            .effects
            .get(id.as_str())
            .ok_or_else(|| ActiveError::UnknownEffect(id.clone()))?;
        let decision = Policy::compile(self, content).decide(
            if_content::Action::ApplyEffect,
            &Subject {
                table: Some("effects"),
                key: Some(id.as_str()),
                tags: &data.tags,
                ..Subject::default()
            },
        );
        if !decision.allowed {
            return Err(ActiveError::Denied {
                reason: decision.reason,
            });
        }
        let source = ActiveSourceId::Effect(id.clone());
        if let Some(entry) = self.entries.iter_mut().find(|e| e.source == source) {
            match data.refresh {
                Refresh::Extend => {
                    if let (Some(Until::At(end)), Some(more)) =
                        (entry.until, span(data.lasts, clock))
                    {
                        entry.until = Some(Until::At(GameTime(end.0.saturating_add(more.0))));
                    } else {
                        entry.until = Some(first_until(data.lasts, now, clock));
                    }
                }
                Refresh::Replace => entry.until = Some(first_until(data.lasts, now, clock)),
                Refresh::Stack => entry.stacks = (entry.stacks + 1).min(data.stack_max),
            }
            entry.param = param;
            self.version += 1;
            return Ok(Applied::Refreshed);
        }

        let mut replaced = None;
        if let Some(group) = &data.group {
            let limit = if group == BLESSING_GROUP {
                content.variable("blessing_limit").unwrap_or(1.0)
            } else {
                1.0
            };
            let active = self.group(content, group);
            #[expect(clippy::cast_precision_loss, reason = "a handful of effects")]
            let full = active.len() as f64 >= limit;
            if full {
                match by {
                    Applier::Player { replace: Some(old) } => {
                        if !active.contains(&old) {
                            return Err(ActiveError::ReplaceNotActive(old));
                        }
                        replaced = Some(old);
                    }
                    Applier::Player { replace: None } | Applier::Auto => {
                        return Err(ActiveError::GroupFull { active });
                    }
                }
            }
        }
        if let Some(old) = &replaced {
            let old = ActiveSourceId::Effect(old.clone());
            self.entries.retain(|e| e.source != old);
        }
        self.entries.push(ActiveEntry {
            until: Some(first_until(data.lasts, now, clock)),
            param,
            ..ActiveEntry::new(source, now)
        });
        self.version += 1;
        Ok(replaced.map_or(Applied::Started, Applied::Replaced))
    }

    /// Removes the effects for which `ended` holds, as one change.
    fn end(&mut self, ended: impl Fn(&ActiveEntry) -> bool) -> Vec<EffectId> {
        let mut gone = Vec::new();
        self.entries.retain(|e| match &e.source {
            ActiveSourceId::Effect(id) if ended(e) => {
                gone.push(id.clone());
                false
            }
            _ => true,
        });
        if !gone.is_empty() {
            self.version += 1;
        }
        gone
    }

    /// Ends effects at the first cycle boundary at or after their end, never before.
    pub(crate) fn expire(&mut self, clock: &ClockConfig, now: GameTime) -> Vec<EffectId> {
        self.end(|e| {
            matches!(e.until, Some(Until::At(at)) if Scheduler::<()>::boundary(clock, at) <= now)
        })
    }

    pub(crate) fn end_session(&mut self) -> Vec<EffectId> {
        self.end(|e| e.until == Some(Until::SessionEnd))
    }

    pub(crate) fn use_charge(&mut self, effect: &EffectId) -> bool {
        let source = ActiveSourceId::Effect(effect.clone());
        for e in &mut self.entries {
            if e.source == source
                && let Some(Until::Charges(left)) = &mut e.until
            {
                *left = left.saturating_sub(1);
                self.version += 1;
            }
        }
        !self
            .end(|e| e.source == source && e.until == Some(Until::Charges(0)))
            .is_empty()
    }

    /// The modifier terms of the active spheres and effects. A stacked effect counts once per stack; the entry's
    /// `param` scopes a global term to that skill.
    pub fn modifiers(&self, content: &Content) -> Vec<Modifier> {
        let mut out = Vec::new();
        for e in &self.entries {
            let (id, source, list) = match &e.source {
                ActiveSourceId::Sphere(id) => {
                    let Some(data) = content.spheres.get(id.as_str()) else {
                        continue;
                    };
                    (id.as_str(), ModifierSource::Sphere, &data.modifiers)
                }
                ActiveSourceId::Effect(id) => {
                    let Some(data) = content.effects.get(id.as_str()) else {
                        continue;
                    };
                    let source = match data.modifier_source {
                        EffectClass::Boost2x => ModifierSource::Boost2x,
                        EffectClass::PostPrestigeBoost => ModifierSource::PostPrestigeBoost,
                        EffectClass::Blessing => ModifierSource::Blessing,
                        EffectClass::Effect => ModifierSource::Effect,
                    };
                    (id.as_str(), source, &data.modifiers)
                }
            };
            for m in list {
                let Some(mut t) = term(m, source, Provenance::Entry(id.to_owned())) else {
                    continue;
                };
                if let Some(skill) = &e.param
                    && t.scope == ModifierScope::Global
                    && m.kind != ModifierKind::CombatStat
                {
                    t.scope = ModifierScope::Skill(skill.as_str().into());
                }
                out.extend(std::iter::repeat_n(t, e.stacks as usize));
            }
        }
        out
    }
}
