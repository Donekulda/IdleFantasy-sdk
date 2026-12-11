//! Why a change to the player's state was refused.

use if_content::{Explanation, ItemId, SkillId};
use thiserror::Error;

use super::LoadoutSlot;

/// Something that can be too little.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resource {
    Coins,
    Item(ItemId),
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum StateError {
    #[error("unknown skill `{skill}`")]
    UnknownSkill { skill: SkillId },
    #[error("unknown item `{item}`")]
    UnknownItem { item: ItemId },
    #[error("not enough {what:?}: need {need}, have {have}")]
    NotEnough {
        what: Resource,
        need: u64,
        have: u64,
    },
    #[error("the inventory is full ({capacity} stacks)")]
    InventoryFull { capacity: u32 },
    #[error("`{item}` is not in the inventory")]
    NotOwned { item: ItemId },
    #[error("`{item}` does not go into {slot:?}")]
    WrongSlot { item: ItemId, slot: LoadoutSlot },
    #[error("the requirements of `{item}` are not met")]
    RequirementNotMet {
        item: ItemId,
        explanation: Explanation,
    },
}
