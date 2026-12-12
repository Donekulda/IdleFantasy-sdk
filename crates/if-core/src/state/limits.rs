//! How much the inventory and the pouch hold, from `variables.json`.

use if_content::Content;

use super::MAX_STACK;

/// The limits in force. Read at each operation, so a mod changes them for existing saves too. Lowering a limit
/// removes nothing the player already holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// `inventory_slots`; `None` (written 0) is unlimited.
    pub inventory_slots: Option<u32>,
    /// `max_stack`, at most [`MAX_STACK`].
    pub max_stack: u32,
    /// `pouch_slots`.
    pub pouch_slots: u32,
    /// `pouch_stack`; `None` (written 0) is unlimited.
    pub pouch_stack: Option<u32>,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            inventory_slots: None,
            max_stack: MAX_STACK,
            pouch_slots: 1,
            pouch_stack: None,
        }
    }
}

impl Limits {
    /// The defaults with every variable that `content` defines.
    pub fn from_content(content: &Content) -> Self {
        let d = Self::default();
        let count = |name| crate::count(content, name);
        let limit = |name| count(name).filter(|&n| n > 0);
        Self {
            inventory_slots: limit("inventory_slots"),
            max_stack: limit("max_stack").map_or(d.max_stack, |n| n.min(MAX_STACK)),
            pouch_slots: count("pouch_slots").unwrap_or(d.pouch_slots),
            pouch_stack: limit("pouch_stack"),
        }
    }
}
