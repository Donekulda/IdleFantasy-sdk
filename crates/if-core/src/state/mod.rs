//! The player's state and the operations that change it.
//!
//! Fields are private: every change goes through an operation on [`GameState`], which checks first and changes
//! second, so a refused operation leaves the state as it was. Source: proposals `state/player-state` and
//! `state/inventory-and-equipment`.

mod equipment;
mod error;
mod inventory;
mod skills;

use if_content::{Content, GuildId, ItemId, RequirementState, SKILLS, SkillId, Table};
use serde::{Deserialize, Serialize};

pub use equipment::{Equipment, LoadoutSlot};
pub use error::{Resource, StateError};
pub use inventory::{Inventory, MAX_STACK};
pub use skills::{Skills, XpOutcome};

use crate::rng::RngState;
use crate::time::{SaveStamps, Timestamp};

/// Everything a save holds about the player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameState {
    skills: Skills,
    inventory: Inventory,
    equipment: Equipment,
    coins: u64,
    stamps: SaveStamps,
    rng: RngState,
}

impl GameState {
    /// A new game. The host supplies the seed and the current time.
    pub fn new(master_seed: u64, now: Timestamp) -> Self {
        Self {
            skills: Skills::default(),
            inventory: Inventory::default(),
            equipment: Equipment::default(),
            coins: 0,
            stamps: SaveStamps::new(now),
            rng: RngState::new(master_seed),
        }
    }

    pub fn skills(&self) -> &Skills {
        &self.skills
    }

    pub fn inventory(&self) -> &Inventory {
        &self.inventory
    }

    pub fn equipment(&self) -> &Equipment {
        &self.equipment
    }

    pub fn coins(&self) -> u64 {
        self.coins
    }

    pub fn stamps(&self) -> SaveStamps {
        self.stamps
    }

    pub fn rng(&self) -> &RngState {
        &self.rng
    }

    /// Records a save at `now`.
    pub fn stamp_save(&mut self, now: Timestamp) {
        self.stamps.stamp(now);
    }

    /// Adds `amount` XP, which the caller has already multiplied.
    pub fn grant_xp(&mut self, skill: &SkillId, amount: u64) -> Result<XpOutcome, StateError> {
        if !SKILLS.contains(&skill.as_str()) {
            return Err(StateError::UnknownSkill {
                skill: skill.clone(),
            });
        }
        Ok(self.skills.add(skill, amount))
    }

    /// Adds coins, saturating at the largest amount.
    pub fn earn_coins(&mut self, amount: u64) {
        self.coins = self.coins.saturating_add(amount);
    }

    pub fn spend_coins(&mut self, amount: u64) -> Result<(), StateError> {
        self.coins = self
            .coins
            .checked_sub(amount)
            .ok_or(StateError::NotEnough {
                what: Resource::Coins,
                need: amount,
                have: self.coins,
            })?;
        Ok(())
    }

    /// Adds up to `qty` of `item` and returns how many were stored (less than `qty` at the stack limit).
    pub fn add_item(
        &mut self,
        content: &Content,
        item: &ItemId,
        qty: u32,
    ) -> Result<u32, StateError> {
        if !content.has_item(item.as_str()) {
            return Err(StateError::UnknownItem { item: item.clone() });
        }
        self.inventory.add(item, qty)
    }

    /// Removes `qty` of `item`. Running out also empties the slots that wear it, which are returned.
    pub fn remove_item(&mut self, item: &ItemId, qty: u32) -> Result<Vec<LoadoutSlot>, StateError> {
        self.inventory.remove(item, qty)?;
        Ok(if self.inventory.count(item.as_str()) == 0 {
            self.equipment.clear_item(item)
        } else {
            Vec::new()
        })
    }

    /// Limits the number of different stacks; `None` is unlimited. Stacks already held stay.
    pub fn set_inventory_capacity(&mut self, capacity: Option<u32>) {
        self.inventory.set_capacity(capacity);
    }

    /// Puts an owned item into `slot`, if the slot takes it and its requirements are met. Returns the slots that
    /// the two-handed rule emptied.
    pub fn equip(
        &mut self,
        content: &Content,
        slot: LoadoutSlot,
        item: &ItemId,
    ) -> Result<Vec<LoadoutSlot>, StateError> {
        let data = content
            .equipment
            .get(item.as_str())
            .ok_or_else(|| StateError::UnknownItem { item: item.clone() })?;
        if self.inventory.count(item.as_str()) == 0 {
            return Err(StateError::NotOwned { item: item.clone() });
        }
        if data.slot != slot.item_slot()
            || slot.style().is_some_and(|s| data.combat_style != Some(s))
        {
            return Err(StateError::WrongSlot {
                item: item.clone(),
                slot,
            });
        }
        if !data.requires.evaluate(self) {
            return Err(StateError::RequirementNotMet {
                item: item.clone(),
                explanation: data.requires.explain(self),
            });
        }
        Ok(self.equipment.put(content, slot, item.clone()))
    }

    /// Empties `slot` and returns what was in it. The item stays in the inventory, where it always was.
    pub fn unequip(&mut self, slot: LoadoutSlot) -> Option<ItemId> {
        self.equipment.take(slot)
    }

    /// `(max((attack + strength) / 2, ranged, magic) * 0.65 + (defense + hitpoints) / 4)`, rounded down, as Android.
    pub fn combat_level(&self) -> u32 {
        let level = |name: &str| u32::from(self.skills.level(&SkillId::from(name)).get());
        // Hundredths of a level, so no float rounding is involved.
        let offence = (65 * (level("attack") + level("strength")) / 2)
            .max(65 * level("ranged"))
            .max(65 * level("magic"));
        let defence = 25 * (level("defense") + level("hitpoints"));
        ((offence + defence) / 100).max(1)
    }

    /// The sum of every skill's level; a skill never trained counts 1.
    pub fn total_level(&self) -> u32 {
        SKILLS
            .iter()
            .map(|s| u32::from(self.skills.level(&SkillId::from(*s)).get()))
            .sum()
    }
}

/// Guilds, flags, entries and badges arrive with their own units: until then nothing gated on them is met.
impl RequirementState for GameState {
    fn skill_level(&self, skill: &SkillId) -> u32 {
        u32::from(self.skills.level(skill).get())
    }

    fn total_level(&self) -> u32 {
        GameState::total_level(self)
    }

    fn combat_level(&self) -> u32 {
        GameState::combat_level(self)
    }

    fn guild_level(&self, _: &GuildId) -> u32 {
        0
    }

    fn has_flag(&self, _: &str) -> bool {
        false
    }

    fn has_entry(&self, _: Table, _: &str) -> bool {
        false
    }

    fn badges(&self) -> u32 {
        0
    }
}
