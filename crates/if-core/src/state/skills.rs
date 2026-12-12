//! Experience per skill. Levels are derived, never stored.

use std::collections::BTreeMap;

use if_content::SkillId;
use serde::{Deserialize, Serialize};

use crate::skills::xp::{Level, level_for_xp};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skills {
    /// Only trained skills are stored.
    xp: BTreeMap<SkillId, u64>,
}

/// The levels before and after an XP grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XpOutcome {
    pub before: Level,
    pub after: Level,
}

impl Skills {
    pub fn xp(&self, skill: &SkillId) -> u64 {
        self.xp.get(skill.as_str()).copied().unwrap_or(0)
    }

    pub fn level(&self, skill: &SkillId) -> Level {
        level_for_xp(self.xp(skill))
    }

    pub(crate) fn add(&mut self, skill: &SkillId, amount: u64) -> XpOutcome {
        let before = self.level(skill);
        if amount > 0 {
            let xp = self.xp.entry(skill.clone()).or_insert(0);
            *xp = xp.saturating_add(amount);
        }
        XpOutcome {
            before,
            after: self.level(skill),
        }
    }
}
