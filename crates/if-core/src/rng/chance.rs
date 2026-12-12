//! Chances as whole numbers on a per-save scale, and the variables that set them.

use if_content::Content;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// The whole number that stands for a certain chance. Fixed per save.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChanceScale(u32);

impl ChanceScale {
    pub const DEFAULT: Self = Self(10_000);
    pub const MIN: u32 = 2;
    pub const MAX: u32 = 1 << 24;

    pub fn new(units: u32) -> Option<Self> {
        (Self::MIN..=Self::MAX)
            .contains(&units)
            .then_some(Self(units))
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

/// A probability in units of `1 / scale`: 0 is never, the scale is always.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Chance(u32);

/// A value that is no probability.
#[derive(Debug, Clone, Copy, PartialEq, Error)]
#[error("a chance must be between 0 and 1, not {0}")]
pub struct ChanceError(pub f64);

/// The result of [`Chance::from_f64`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Converted {
    pub chance: Chance,
    /// The value was so close to 0 or 1 that it was kept one unit away from it.
    pub clamped: bool,
    /// Relative rounding error against the written value.
    pub rel_error: f64,
}

impl Chance {
    pub const NEVER: Self = Self(0);

    pub fn always(scale: ChanceScale) -> Self {
        Self(scale.0)
    }

    /// `units` of `scale`, at most certain.
    pub fn from_units(units: u32, scale: ChanceScale) -> Self {
        Self(units.min(scale.0))
    }

    /// Rounds a content or derived value. Exactly 0 and 1 stay exact; anything between never becomes either.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the value is in 0..=1 and the scale at most 2^24"
    )]
    pub fn from_f64(value: f64, scale: ChanceScale) -> Result<Converted, ChanceError> {
        if !(0.0..=1.0).contains(&value) {
            return Err(ChanceError(value));
        }
        let rounded = (value * f64::from(scale.0)).round() as u32;
        let units = if value > 0.0 && value < 1.0 {
            rounded.clamp(1, scale.0 - 1)
        } else {
            rounded
        };
        let rel_error = if value > 0.0 {
            (f64::from(units) / f64::from(scale.0) - value).abs() / value
        } else {
            0.0
        };
        Ok(Converted {
            chance: Self(units),
            clamped: units != rounded,
            rel_error,
        })
    }

    pub fn units(self) -> u32 {
        self.0
    }

    /// For display only; never used in a roll.
    pub fn to_f64(self, scale: ChanceScale) -> f64 {
        f64::from(self.0) / f64::from(scale.0)
    }
}

/// How far rolls are pulled toward even odds, in units of the scale. 0 is the designed chances.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entropy(u32);

impl Entropy {
    pub const NONE: Self = Self(0);

    pub fn new(units: u32, scale: ChanceScale) -> Self {
        Self(units.min(scale.0))
    }

    pub fn units(self) -> u32 {
        self.0
    }
}

/// The chance settings of a new save.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChanceVars {
    pub scale: ChanceScale,
    /// Base entropy before modifiers.
    pub entropy: Entropy,
    /// Chance of chaos intervention at full entropy.
    pub chaos_max: Chance,
    pub chaos_max_extra: u32,
}

impl Default for ChanceVars {
    fn default() -> Self {
        Self {
            scale: ChanceScale::DEFAULT,
            entropy: Entropy::NONE,
            chaos_max: Chance(5_000),
            chaos_max_extra: 1,
        }
    }
}

impl ChanceVars {
    /// The defaults with every variable that `content` defines. Content validation rejects unusable values.
    pub fn from_content(content: &Content) -> Self {
        let d = Self::default();
        let whole = |name| {
            content
                .variable(name)
                .filter(|n| (0.0..=f64::from(u32::MAX)).contains(n) && n.fract() == 0.0)
                .map(to_u32)
        };
        let scale = whole("chance_scale")
            .and_then(ChanceScale::new)
            .unwrap_or(d.scale);
        let fraction = |name| {
            content
                .variable(name)
                .and_then(|v| Chance::from_f64(v, scale).ok())
                .map(|c| c.chance)
        };
        Self {
            scale,
            entropy: fraction("entropy").map_or(d.entropy, |c| Entropy(c.units())),
            chaos_max: fraction("chaos_intervention_max").unwrap_or_else(|| {
                // The default share, on this scale.
                Chance(scale.get() / 2)
            }),
            chaos_max_extra: whole("chaos_intervention_max_extra").unwrap_or(d.chaos_max_extra),
        }
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "callers check the range and the fraction"
)]
fn to_u32(n: f64) -> u32 {
    n as u32
}
