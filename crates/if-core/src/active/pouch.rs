//! The potion pouch: the only potions usable in combat, locked while a combat session runs.
//!
//! Potions in the pouch have left the inventory, so a second session cannot count them again. There is no pouch item
//! yet: the number of slots is the `pouch_slots` variable (1, as Android's single potion).

use if_content::{Content, ItemId};
use serde::{Deserialize, Serialize};

use super::ActiveError;

/// Whether `item` is brewed by a herblore recipe, plain or enhanced.
pub fn is_potion(content: &Content, item: &ItemId) -> bool {
    let key = content.canonical(item.as_str());
    let (ns, local) = key.split_once(':').map_or(("", key), |(ns, l)| (ns, l));
    match local.strip_prefix("enhanced_") {
        Some(plain) if ns.is_empty() => content.herblore_recipes.contains_key(plain),
        Some(plain) => content
            .herblore_recipes
            .contains_key(format!("{ns}:{plain}").as_str()),
        None => content.herblore_recipes.contains_key(key),
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pouch {
    /// In use order; grows as slots are filled.
    slots: Vec<Option<(ItemId, u32)>>,
    locked: bool,
}

impl Pouch {
    pub fn is_locked(&self) -> bool {
        self.locked
    }

    /// The filled slots in use order.
    pub fn contents(&self) -> impl Iterator<Item = (&ItemId, u32)> {
        self.slots.iter().flatten().map(|(item, n)| (item, *n))
    }

    pub(crate) fn check_unlocked(&self) -> Result<(), ActiveError> {
        if self.locked {
            Err(ActiveError::PouchLocked)
        } else {
            Ok(())
        }
    }

    /// `size` is the number of slots in force.
    pub(crate) fn check_slot(&self, slot: usize, size: u32) -> Result<(), ActiveError> {
        self.check_unlocked()?;
        if slot >= size as usize {
            return Err(ActiveError::NoSuchPouchSlot { slot });
        }
        Ok(())
    }

    /// Swaps the content of a slot and returns what was there.
    pub(crate) fn replace(
        &mut self,
        slot: usize,
        with: Option<(ItemId, u32)>,
    ) -> Option<(ItemId, u32)> {
        if slot >= self.slots.len() {
            with.as_ref()?;
            self.slots.resize(slot + 1, None);
        }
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
