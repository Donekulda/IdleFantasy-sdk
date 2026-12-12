//! The situation the player is in (ADR 0007): the active spheres and effects, the policy their rules form, and the
//! potion pouch. Source: proposal `core/spheres-and-effects`.

mod policy;
mod pouch;
mod set;

use if_content::{EffectId, Explanation, ItemId, SphereId};
use thiserror::Error;

pub use policy::{Decision, LockReason, Policy, Reason, Subject};
pub use pouch::{Pouch, is_potion};
pub use set::{ActiveEntry, ActiveSet, ActiveSourceId, Applied, Applier, Until};

use crate::state::StateError;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ActiveError {
    #[error("unknown sphere `{0}`")]
    UnknownSphere(SphereId),
    #[error("unknown effect `{0}`")]
    UnknownEffect(EffectId),
    #[error("the game mode is chosen once")]
    GameModeFixed,
    #[error("the requirements of `{sphere}` are not met")]
    RequirementNotMet {
        sphere: SphereId,
        explanation: Explanation,
    },
    #[error("denied by the rules in force")]
    Denied { reason: Option<Reason> },
    /// The group is at its limit; name one of `active` to replace it.
    #[error("the group already has its limit of active effects")]
    GroupFull { active: Vec<EffectId> },
    #[error("`{0}` is not active in that group")]
    ReplaceNotActive(EffectId),
    #[error("the pouch is locked while a combat session runs")]
    PouchLocked,
    #[error("the pouch has no slot {slot}")]
    NoSuchPouchSlot { slot: usize },
    #[error("a pouch slot holds at most {max} potions")]
    PouchStackFull { max: u32 },
    #[error("`{item}` is not a potion")]
    NotAPotion { item: ItemId },
    #[error(transparent)]
    State(#[from] StateError),
}
