# Glossary

Shared terminology across the game domains of the SDK. One word per concept; the words under _Avoid_ name the same
concept and are not used. "Domain" itself means an area of game rules (`docs/domains/<domain>/`).

> Status: draft. Terms settled while grilling the open questions of Phases 0 to 2 (2026-12-08); the designs behind them are
> in the proposals `core/spheres-and-effects`, `core/game-clock` and `core/entropy` (to be written).

## Spheres and effects

**Sphere**:
A named bundle of rules, modifiers and traits that applies to the player while the player is in it; the player can be in
several spheres at once.
_Avoid_: domain, context, player context, role

**Game mode**:
A sphere chosen for the whole save, such as Ironman.
_Avoid_: mod, account type

**Realm**:
A sphere for the part of the world the player is in; exactly one realm is active at a time (Mainland, Elder Isle).
_Avoid_: region, zone, island mode

**Event**:
A sphere that is active for a calendar window, such as a seasonal event.

**Ironman**:
The game mode whose sphere switches off boosts that are not earned (the purchased XP boost, blessings, the Goose pet, capes).
_Avoid_: purchased origin

**Effect**:
A bonus or penalty applied to the player for a duration or a number of charges, such as a blessing, a potion or the XP boost.
_Avoid_: buff, sphere (for timed bonuses)

**Active set**:
The spheres and effects the player is in at a moment, each with when it started and when it ends.
_Avoid_: memberships, flags

**Effect group**:
A set of effects of which at most one is active, such as the blessings.

**Consumable**:
An item that applies an effect when used; the item and the effect are separate things.

**Pouch**:
The equipped container whose potions are the only ones usable during combat; it is locked while combat runs.
_Avoid_: potion bag, quick slots

**Failure outcome**:
What happens when applying an effect fails; by default nothing, with the cost still consumed.

## Policy

**Policy rule**:
A sphere's statement that an action on a selection of things is allowed or denied; a denial always wins.
_Avoid_: permission, context rule

**Action**:
Something the player or the engine does that the policy is asked about, such as buying, trading or applying a modifier.

**Selector**:
The description of which things a policy rule covers: a table, keys, tags or modifier sources.

**Trait**:
A named, coded behaviour that content attaches to an entry, with parameters.
_Avoid_: param, flag

## Time

**Game clock**:
The game's own time, counted in ticks; it runs from the wall clock and can be sped up.
_Avoid_: system time, real time (for game time)

**Tick**:
The smallest unit of game time.

**Cycle**:
The period at whose boundaries scheduled work (expiries, charges, resets) happens.

**Heartbeat**:
The rate at which wall time becomes game time.

**Warp**:
A temporary speed-up of the heartbeat, paid for with time essence.
_Avoid_: fast forward, time skip

**Offline settlement**:
How the game pays out the time the player was away; a game rule with interchangeable strategies.
_Avoid_: offline catch-up, offline progress (for the rule)

**Offline cap**:
The longest stretch of time away that offline settlement pays out.

**Time essence**:
The currency offline time turns into, spent on warps.
_Avoid_: essence (alone)

**Elder essence**:
The Elder Isle currency.
_Avoid_: essence (alone)

## Chance

**Chance**:
The probability that something happens, from 0 (never) to 1 (always).
_Avoid_: rate, odds (for probabilities)

**Weight**:
A relative number that sets how likely one outcome of a table is against the others; not a chance.

**Chance scale**:
The whole number that stands for a chance of 1 inside a save; it sets the precision of chances.

**Entropy**:
How far every chance and weight is pushed toward a coin flip; 0 keeps the designed chances.
_Avoid_: chaos, randomness (for the setting)

**Luck intervention**:
A roll, driven by entropy, that makes a weighted table yield more than one outcome; luck can be good or bad.
_Avoid_: bonus roll, double drop

## Content

**Typed ID**:
The key of a content entry together with the kind of entry it names (item, skill, enemy, ...).
_Avoid_: string key, raw key
