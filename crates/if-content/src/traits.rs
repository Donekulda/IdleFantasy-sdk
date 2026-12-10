//! Traits: behaviour bound to data by tag (ADR 0002, *Data-driven behaviour*).
//!
//! JSON: `"traits": { "food": { "heals": 12 }, "two_handed": {} }`. The tag set is closed: an unknown tag or a
//! missing, unknown or mistyped parameter does not fail loading; it is kept as [`RejectedTrait`] and reported by
//! validation with file, key and layer.

use serde::de::{Deserialize, Deserializer};
use serde::ser::{Serialize, SerializeMap, Serializer};
use serde_json::Value;

use crate::KeyMap;

/// One understood trait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trait {
    /// Eating the item restores `heals` hitpoints (from cooking `healing_value`).
    Food { heals: u32 },
    /// The weapon occupies both hands (from equipment `two_handed`).
    TwoHanded,
}

/// A trait the SDK does not understand, kept for the validation report.
#[derive(Debug, Clone, PartialEq)]
pub struct RejectedTrait {
    pub tag: String,
    pub params: Value,
    pub reason: String,
}

/// The `traits` of an entry: the understood ones and the rejected ones.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Traits {
    pub known: Vec<Trait>,
    pub rejected: Vec<RejectedTrait>,
}

pub const TRAIT_TAGS: &[&str] = &["food", "two_handed"];

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct FoodParams {
    heals: u32,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct NoParams {}

impl Trait {
    pub fn tag(&self) -> &'static str {
        match self {
            Self::Food { .. } => "food",
            Self::TwoHanded => "two_handed",
        }
    }

    fn params(&self) -> Value {
        match self {
            Self::Food { heals } => serde_json::json!({ "heals": heals }),
            Self::TwoHanded => serde_json::json!({}),
        }
    }

    /// Reads one `tag: params` pair.
    pub fn parse(tag: &str, params: &Value) -> Result<Self, String> {
        let bad = |e: serde_json::Error| format!("trait `{tag}`: {e}");
        match tag {
            "food" => {
                let FoodParams { heals } = FoodParams::deserialize(params).map_err(bad)?;
                Ok(Self::Food { heals })
            }
            "two_handed" => {
                NoParams::deserialize(params).map_err(bad)?;
                Ok(Self::TwoHanded)
            }
            other => Err(format!(
                "unknown trait `{other}` (known: {})",
                TRAIT_TAGS.join(", ")
            )),
        }
    }
}

impl Traits {
    pub fn is_empty(&self) -> bool {
        self.known.is_empty() && self.rejected.is_empty()
    }

    pub fn has(&self, tag: &str) -> bool {
        self.known.iter().any(|t| t.tag() == tag) || self.rejected.iter().any(|t| t.tag == tag)
    }

    /// Adds `t` unless the entry already states a trait with the same tag (explicit data wins).
    pub fn add_default(&mut self, t: Trait) {
        if !self.has(t.tag()) {
            self.known.push(t);
        }
    }

    pub fn food(&self) -> Option<u32> {
        self.known.iter().find_map(|t| match t {
            Trait::Food { heals } => Some(*heals),
            Trait::TwoHanded => None,
        })
    }

    pub fn two_handed(&self) -> bool {
        self.known.contains(&Trait::TwoHanded)
    }
}

impl<'de> Deserialize<'de> for Traits {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = KeyMap::<String, Value>::deserialize(deserializer)?;
        let mut traits = Traits::default();
        for (tag, params) in raw {
            match Trait::parse(&tag, &params) {
                Ok(t) => traits.known.push(t),
                Err(reason) => traits.rejected.push(RejectedTrait {
                    tag,
                    params,
                    reason,
                }),
            }
        }
        Ok(traits)
    }
}

impl Serialize for Traits {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.known.len() + self.rejected.len()))?;
        for t in &self.known {
            map.serialize_entry(t.tag(), &t.params())?;
        }
        for t in &self.rejected {
            map.serialize_entry(&t.tag, &t.params)?;
        }
        map.end()
    }
}
