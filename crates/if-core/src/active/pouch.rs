//! The potion pouch: the only potions usable in combat, locked while a combat session runs.
//!
//! Potions in the pouch have left the inventory, so a second session cannot count them again. There is no pouch item
//! yet: the pouch has one slot, as Android's single potion.

use if_content::{Content, ItemId};
use serde::{Deserialize, Serialize};

use super::ActiveError;

/// Whether `item` is brewed by a herblore recipe, plain or enhanced.
pub fn is_potion(content: &Content, item: &ItemId) -> bool {
    let key = item.as_str();
    content
        .herblore_recipes
        .contains_key(key.strip_prefix("enhanced_").unwrap_or(key))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pouch {
    /// In use order.
    slots: Vec<Option<(ItemId, u32)>>,
    locked: bool,
}

impl Default for Pouch {
    fn default() -> Self {
        Self {
            slots: vec![None],
            locked: false,
        }
    }
}

impl Pouch {
    pub fn size(&self) -> usize {
        self.slots.len()
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    /// The filled slots in use order.
    pub fn contents(&self) -> impl Iterator<Item = (&ItemId, u32)> {
        self.slots.iter().flatten().map(|(item, n)| (item, *n))
    }

    pub(crate) fn check_slot(&self, slot: usize) -> Result<(), ActiveError> {
        if self.locked {
            Err(ActiveError::PouchLocked)
        } else if slot >= self.slots.len() {
            Err(ActiveError::NoSuchPouchSlot { slot })
        } else {
            Ok(())
        }
    }

    /// Swaps the content of a checked slot.
    pub(crate) fn replace(
        &mut self,
        slot: usize,
        with: Option<(ItemId, u32)>,
    ) -> Option<(ItemId, u32)> {
        std::mem::replace(&mut self.slots[slot], with)
    }

    pub(crate) fn lock(&mut self) -> Vec<(ItemId, u32)> {
        self.locked = true;
        self.contents().map(|(item, n)| (item.clone(), n)).collect()
    }

    pub(crate) fn settle(&mut self, used: &[(ItemId, u32)]) {
        for (item, mut n) in used.iter().cloned() {
            for slot in &mut self.slots {
                if let Some((held, have)) = slot
                    && *held == item
                {
                    let taken = n.min(*have);
                    *have -= taken;
                    n -= taken;
                    if *have == 0 {
                        *slot = None;
                    }
                }
            }
        }
        self.locked = false;
    }
}
