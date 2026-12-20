# Player state — rules

Rules as implemented by the SDK. Code: `crates/if-core/src/state/`. Sources:
[player state](../../proposals/state/player-state.md) and
[inventory and equipment](../../proposals/state/inventory-and-equipment.md).

> Status: draft.

- A save holds XP per skill, item counts, worn items, coins, the save stamps and the RNG state. Levels are derived.
- XP and coins saturate; spending more coins than held is refused.
- A stack is never empty and holds at most `max_stack` (`i32::MAX`); adding past that stores what fits. The number of
  stacks is `inventory_slots` (0, unlimited) unless the save sets its own capacity.
- The limits are variables read at each operation, so a mod changes them for existing saves. Lowering one removes
  nothing already held.
- There are 22 positions: a weapon per combat style, nine armour and accessory slots and nine tool slots. A worn item
  stays counted in the inventory; losing the last copy empties its position.
- Equipping needs the item owned, of the position's kind (and style, for weapons) and its requirements met.
- A two-handed weapon takes off the shield; a shield takes off the active (first filled) weapon when it is two-handed.
- Combat level: `0.65 * max((attack + strength) / 2, ranged, magic) + (defense + hitpoints) / 4`, rounded down,
  at least 1. Total level counts every skill, an untrained one as 1.
- Not built: loadouts, item locks, capes, the Elder Isle skills, guilds, entries and badges (requirements on
  those are not met yet). Flags are built: `GameState::set_flag` sets one and a flag requirement reads it.

## Active set, policy and pouch

Code: `crates/if-core/src/active/`. Source: [`core/spheres-and-effects`](../../proposals/core/spheres-and-effects.md),
[ADR 0007](../../architecture/decisions/0007-spheres-effects-and-policy.md).

- A new game is in the sphere `standard` (game mode, fixed) on `mainland` (realm). Entering a realm replaces the realm.
- An effect ends at a game time (at the first cycle boundary at or after it), after its charges, or with the session.
  Applying it again extends, replaces or stacks it.
- `blessing_limit` (1) caps the group `blessing`; other groups hold one. At the limit a different effect is refused;
  only the player naming one to replace removes it.
- Policy: default allow. A deny wins unless it is `overridable` and an active allow matches.
- On the Elder Isle: boosts, pets and blessings (overridable), prestige XP, yield and duration, and gear tool, XP,
  yield, coin and input-save terms are denied. Combat gear and prestige combat bonuses stay.
- The pouch has `pouch_slots` slots (1), each holding up to `pouch_stack` potions (0, unlimited). Potions in it have
  left the inventory. It is locked from the start of a combat session until settlement removes the used potions.
- `pouch_slots` validates from 1 to 128. The upper bound is a typo guard, not a design limit: the pouch is the
  equipment slot for potions, and no real loadout comes near 128.
