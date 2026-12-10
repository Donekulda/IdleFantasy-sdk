//! The rolls of a session: yes/no, ranges, the rounding roll and weighted picks.

use super::{Chance, ChanceScale, ChanceVars, Entropy, Rng};

/// `p + (1/2 - p) * e`, rounded to the nearest unit. Never and always are left exact.
pub fn blend_chance(p: Chance, e: Entropy, scale: ChanceScale) -> Chance {
    let (units, s, e) = (
        u64::from(p.units()),
        u64::from(scale.get()),
        u64::from(e.units()),
    );
    if units == 0 || units >= s {
        return p;
    }
    let blended = (2 * units * (s - e) + s * e + s) / (2 * s);
    Chance::from_units(u32::try_from(blended).unwrap_or(u32::MAX), scale)
}

/// Chance of chaos intervention: `max * e^2`, the shipped `chaos_intervention` curve in integers.
pub fn chaos_chance(e: Entropy, max: Chance, scale: ChanceScale) -> Chance {
    let (e, s) = (u128::from(e.units()), u128::from(scale.get()));
    let units = u128::from(max.units()) * e * e / (s * s);
    Chance::from_units(u32::try_from(units).unwrap_or(u32::MAX), scale)
}

/// Which side of a roll its success helps (`core/luck`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Favours {
    First,
    Second,
}

/// A yes/no roll as a rule declares it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChanceRoll {
    pub chance: Chance,
    /// Whom luck would help; `None` for rolls luck never touches. Reserved: no rule reads it yet.
    pub favours: Option<Favours>,
}

/// How a table takes part in chaos intervention.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ChaosSetting {
    Off,
    /// Up to `chaos_intervention_max_extra` extra outcomes.
    #[default]
    Default,
    /// This table's own limit.
    MaxExtra(u32),
}

/// Outcomes with plain integer weights.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightedTable<T> {
    pub entries: Vec<WeightedEntry<T>>,
    pub chaos: ChaosSetting,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightedEntry<T> {
    pub outcome: T,
    /// 0 means never picked, whatever the entropy.
    pub weight: u32,
    /// Outcomes of one group exclude each other within a pick.
    pub exclusive: Option<String>,
}

/// The outcomes of one pick, in the order drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picks<'t, T> {
    pub first: &'t T,
    /// Added by chaos intervention (reinforcements, for spawn tables).
    pub extra: Vec<&'t T>,
}

/// A stream together with the chance settings that hold for a whole session.
pub struct Rolls<'a> {
    rng: &'a mut dyn Rng,
    scale: ChanceScale,
    entropy: Entropy,
    chaos_max: Chance,
    chaos_max_extra: u32,
}

impl<'a> Rolls<'a> {
    /// `entropy` is the resolved value of the session: the variable plus modifiers.
    pub fn new(rng: &'a mut dyn Rng, vars: &ChanceVars, entropy: Entropy) -> Self {
        Self {
            rng,
            scale: vars.scale,
            entropy,
            chaos_max: vars.chaos_max,
            chaos_max_extra: vars.chaos_max_extra,
        }
    }

    /// Yes or no, blended by entropy. Never and always draw nothing.
    pub fn chance(&mut self, p: Chance) -> bool {
        self.plain(blend_chance(p, self.entropy, self.scale))
    }

    /// A declared roll. Luck is not built, so this is [`chance`](Rolls::chance).
    pub fn roll(&mut self, roll: ChanceRoll) -> bool {
        self.chance(roll.chance)
    }

    fn plain(&mut self, p: Chance) -> bool {
        match p.units() {
            0 => false,
            u if u >= self.scale.get() => true,
            u => self.rng.below(u64::from(self.scale.get())) < u64::from(u),
        }
    }

    /// A number in `min..=max`, untouched by entropy. `min` when the range is empty or a single value.
    pub fn range(&mut self, min: i64, max: i64) -> i64 {
        if max <= min {
            return min;
        }
        match max.abs_diff(min).checked_add(1) {
            Some(n) => min.wrapping_add_unsigned(self.rng.below(n)),
            None => self.rng.next_u64().cast_signed(),
        }
    }

    /// True with probability `numerator / denominator`: the rounding roll of a fractional quantity. Arithmetic,
    /// not a chance, so entropy leaves it alone.
    pub fn fraction(&mut self, numerator: u64, denominator: u64) -> bool {
        match numerator {
            0 => false,
            n if n >= denominator => true,
            n => self.rng.below(denominator) < n,
        }
    }

    /// One weighted pick, then chaos intervention. `cap` is how many extra outcomes the encounter can still take
    /// (shared with luck reinforcements). `None` when no entry has a weight.
    ///
    /// # Panics
    /// When the table is too large for its weights (content validation rules this out).
    pub fn pick<'t, T>(&mut self, table: &'t WeightedTable<T>, cap: u32) -> Option<Picks<'t, T>> {
        let mut left: Vec<&WeightedEntry<T>> =
            table.entries.iter().filter(|e| e.weight > 0).collect();
        // Blended weights as exact integers: `w * n * (S - e) + sum * e`.
        let n = left.len() as u128;
        let sum: u128 = left.iter().map(|e| u128::from(e.weight)).sum();
        let s = u128::from(self.scale.get());
        let e = u128::from(self.entropy.units());
        let weight = |entry: &WeightedEntry<T>| u128::from(entry.weight) * n * (s - e) + sum * e;

        let entries = left.len();
        let first = self.draw(&mut left, weight)?;
        let max_extra = match table.chaos {
            ChaosSetting::Off => 0,
            ChaosSetting::Default => self.chaos_max_extra,
            ChaosSetting::MaxExtra(m) => m,
        }
        .min(cap);
        let chaos = chaos_chance(self.entropy, self.chaos_max, self.scale);
        let mut extra = Vec::new();
        let mut groups: Vec<&str> = first.exclusive.as_deref().into_iter().collect();
        let mut taken = 0;
        while entries > 1 && taken < max_extra && !left.is_empty() && self.plain(chaos) {
            taken += 1;
            let next = self.draw(&mut left, weight)?;
            match next.exclusive.as_deref() {
                // Dropped, not drawn again.
                Some(group) if groups.contains(&group) => {}
                group => {
                    groups.extend(group);
                    extra.push(&next.outcome);
                }
            }
        }
        Some(Picks {
            first: &first.outcome,
            extra,
        })
    }

    /// Takes one entry out of `left`, in proportion to `weight`.
    fn draw<'t, T>(
        &mut self,
        left: &mut Vec<&'t WeightedEntry<T>>,
        weight: impl Fn(&WeightedEntry<T>) -> u128,
    ) -> Option<&'t WeightedEntry<T>> {
        let total: u128 = left.iter().map(|e| weight(e)).sum();
        if total == 0 {
            return None;
        }
        let total = u64::try_from(total).expect("content validation bounds a table's weights");
        let mut roll = u128::from(self.rng.below(total));
        let index = left.iter().position(|e| {
            let w = weight(e);
            let hit = roll < w;
            roll = roll.saturating_sub(w);
            hit
        })?;
        Some(left.remove(index))
    }
}
