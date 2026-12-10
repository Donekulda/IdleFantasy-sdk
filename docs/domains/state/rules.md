# Player state — rules

Rules as implemented by the SDK. Code: `crates/if-core/src/state/`. Sources:
[player state](../../proposals/state/player-state.md) and
[inventory and equipment](../../proposals/state/inventory-and-equipment.md).

> Status: draft.

- A save holds XP per skill, item counts, worn items, coins, the save stamps and the RNG state. Levels are derived.
- XP and coins saturate; spending more coins than held is refused.
- A stack is never empty and holds at most `i32::MAX`; adding past that stores what fits. The number of stacks is
  unlimited unless a capacity is set.
- There are 22 positions: a weapon per combat style, nine armour and accessory slots and nine tool slots. A worn item
  stays counted in the inventory; losing the last copy empties its position.
- Equipping needs the item owned, of the position's kind (and style, for weapons) and its requirements met.
- A two-handed weapon takes off the shield; a shield takes off the active (first filled) weapon when it is two-handed.
- Combat level: `0.65 * max((attack + strength) / 2, ranged, magic) + (defense + hitpoints) / 4`, rounded down,
  at least 1. Total level counts every skill, an untrained one as 1.
- Not built: loadouts, item locks, capes, the Elder Isle skills, flags, guilds, entries and badges (requirements on
  those are not met yet).
