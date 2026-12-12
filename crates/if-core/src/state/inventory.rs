//! Item counts. A stack is never empty and never above [`MAX_STACK`].

use std::collections::BTreeMap;

use if_content::ItemId;
use serde::{Deserialize, Serialize};

use super::{Limits, Resource, StateError};

/// The ceiling of the `max_stack` variable: Android's limit (a Kotlin `Int`), which keeps counts exact across the FFI.
pub const MAX_STACK: u32 = i32::MAX.cast_unsigned();

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inventory {
    items: BTreeMap<ItemId, u32>,
    /// Most different stacks of this save; `None` leaves the `inventory_slots` variable in force.
    capacity: Option<u32>,
}

impl Inventory {
    pub fn count(&self, item: &str) -> u32 {
        self.items.get(item).copied().unwrap_or(0)
    }

    /// Every stack, in item order.
    pub fn iter(&self) -> impl Iterator<Item = (&ItemId, u32)> {
        self.items.iter().map(|(item, &n)| (item, n))
    }

    pub fn capacity(&self) -> Option<u32> {
        self.capacity
    }

    pub(crate) fn set_capacity(&mut self, capacity: Option<u32>) {
        self.capacity = capacity;
    }

    /// Returns how many were stored.
    pub(crate) fn add(
        &mut self,
        item: &ItemId,
        qty: u32,
        limits: &Limits,
    ) -> Result<u32, StateError> {
        let have = self.count(item.as_str());
        let stored = qty.min(limits.max_stack.saturating_sub(have));
        if stored == 0 {
            return Ok(0);
        }
        if have == 0
            && let Some(capacity) = self.capacity.or(limits.inventory_slots)
            && self.items.len() >= capacity as usize
        {
            return Err(StateError::InventoryFull { capacity });
        }
        self.items.insert(item.clone(), have + stored);
        Ok(stored)
    }

    /// Takes back what left this inventory earlier; never refused.
    pub(crate) fn give_back(&mut self, item: &ItemId, qty: u32) {
        let have = self.count(item.as_str());
        let total = have.saturating_add(qty).min(MAX_STACK);
        if total > 0 {
            self.items.insert(item.clone(), total);
        }
    }

    pub(crate) fn remove(&mut self, item: &ItemId, qty: u32) -> Result<(), StateError> {
        let have = self.count(item.as_str());
        let left = have.checked_sub(qty).ok_or_else(|| StateError::NotEnough {
            what: Resource::Item(item.clone()),
            need: u64::from(qty),
            have: u64::from(have),
        })?;
        if left == 0 {
            self.items.remove(item.as_str());
        } else {
            self.items.insert(item.clone(), left);
        }
        Ok(())
    }
}
