//! What is worn: one item per position. Worn items stay counted in the inventory.

use std::collections::BTreeMap;

use if_content::{CombatStyle, Content, EquipSlot, ItemId};
use serde::{Deserialize, Serialize};

/// A position on the character. [`EquipSlot`] is the kind of an item; a character has one weapon position per
/// combat style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadoutSlot {
    WeaponAttack,
    WeaponStrength,
    WeaponRanged,
    WeaponMagic,
    Head,
    Body,
    Legs,
    Boots,
    Cape,
    Ring,
    Necklace,
    Shield,
    Signet,
    Pickaxe,
    Axe,
    FishingRod,
    Hoe,
    Hammer,
    Tinderbox,
    GrapplingHook,
    FryingPan,
    Lockpick,
}

/// The weapon positions in the order that decides the active one.
const WEAPONS: [LoadoutSlot; 4] = [
    LoadoutSlot::WeaponAttack,
    LoadoutSlot::WeaponStrength,
    LoadoutSlot::WeaponRanged,
    LoadoutSlot::WeaponMagic,
];

impl LoadoutSlot {
    pub const ALL: [LoadoutSlot; 22] = [
        Self::WeaponAttack,
        Self::WeaponStrength,
        Self::WeaponRanged,
        Self::WeaponMagic,
        Self::Head,
        Self::Body,
        Self::Legs,
        Self::Boots,
        Self::Cape,
        Self::Ring,
        Self::Necklace,
        Self::Shield,
        Self::Signet,
        Self::Pickaxe,
        Self::Axe,
        Self::FishingRod,
        Self::Hoe,
        Self::Hammer,
        Self::Tinderbox,
        Self::GrapplingHook,
        Self::FryingPan,
        Self::Lockpick,
    ];

    /// The kind of item this position takes.
    pub fn item_slot(self) -> EquipSlot {
        match self {
            Self::WeaponAttack | Self::WeaponStrength | Self::WeaponRanged | Self::WeaponMagic => {
                EquipSlot::Weapon
            }
            Self::Head => EquipSlot::Head,
            Self::Body => EquipSlot::Body,
            Self::Legs => EquipSlot::Legs,
            Self::Boots => EquipSlot::Boots,
            Self::Cape => EquipSlot::Cape,
            Self::Ring => EquipSlot::Ring,
            Self::Necklace => EquipSlot::Necklace,
            Self::Shield => EquipSlot::Shield,
            Self::Signet => EquipSlot::Signet,
            Self::Pickaxe => EquipSlot::Pickaxe,
            Self::Axe => EquipSlot::Axe,
            Self::FishingRod => EquipSlot::FishingRod,
            Self::Hoe => EquipSlot::Hoe,
            Self::Hammer => EquipSlot::Hammer,
            Self::Tinderbox => EquipSlot::Tinderbox,
            Self::GrapplingHook => EquipSlot::GrapplingHook,
            Self::FryingPan => EquipSlot::FryingPan,
            Self::Lockpick => EquipSlot::Lockpick,
        }
    }

    /// The combat style of a weapon position.
    pub fn style(self) -> Option<CombatStyle> {
        match self {
            Self::WeaponAttack => Some(CombatStyle::Attack),
            Self::WeaponStrength => Some(CombatStyle::Strength),
            Self::WeaponRanged => Some(CombatStyle::Ranged),
            Self::WeaponMagic => Some(CombatStyle::Magic),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Equipment {
    slots: BTreeMap<LoadoutSlot, ItemId>,
}

impl Equipment {
    pub fn item(&self, slot: LoadoutSlot) -> Option<&ItemId> {
        self.slots.get(&slot)
    }

    /// Every filled position.
    pub fn iter(&self) -> impl Iterator<Item = (LoadoutSlot, &ItemId)> {
        self.slots.iter().map(|(&slot, item)| (slot, item))
    }

    /// The weapon position in use: the first filled one.
    fn active_weapon(&self) -> Option<LoadoutSlot> {
        WEAPONS.into_iter().find(|s| self.slots.contains_key(s))
    }

    /// Fills `slot` (already checked) and returns what the two-handed rule emptied: a two-handed weapon takes the
    /// shield off, and a shield takes the active two-handed weapon off.
    pub(super) fn put(
        &mut self,
        content: &Content,
        slot: LoadoutSlot,
        item: ItemId,
    ) -> Vec<LoadoutSlot> {
        let two_handed = |item: &ItemId| {
            content
                .equipment
                .get(item.as_str())
                .is_some_and(|e| e.two_handed)
        };
        let conflict = if slot.style().is_some() && two_handed(&item) {
            Some(LoadoutSlot::Shield)
        } else if slot == LoadoutSlot::Shield {
            self.active_weapon()
                .filter(|s| self.slots.get(s).is_some_and(two_handed))
        } else {
            None
        };
        self.slots.insert(slot, item);
        conflict
            .filter(|s| self.slots.remove(s).is_some())
            .into_iter()
            .collect()
    }

    pub(super) fn take(&mut self, slot: LoadoutSlot) -> Option<ItemId> {
        self.slots.remove(&slot)
    }

    pub(super) fn clear_item(&mut self, item: &ItemId) -> Vec<LoadoutSlot> {
        let cleared: Vec<_> = self
            .iter()
            .filter(|(_, worn)| *worn == item)
            .map(|(slot, _)| slot)
            .collect();
        for slot in &cleared {
            self.slots.remove(slot);
        }
        cleared
    }
}
