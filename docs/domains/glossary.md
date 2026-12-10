# Glossary

Shared terminology across the game domains of the SDK. One word per concept; the words under _Avoid_ name the same
concept and are not used. "Domain" itself means an area of game rules (`docs/domains/<domain>/`).

> Status: draft. Terms settled while grilling the open questions of Phases 0 to 2 (2026-12-08) and of the Phase 3 proposals
> (2026-12-10); the designs behind them are in the proposals `core/spheres-and-effects`, `core/game-clock`, `core/entropy` and
> `core/luck`.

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
The game mode whose sphere switches off everything that is bought or granted rather than earned, such as buying, the XP
boost, most blessings and most pets.
_Avoid_: purchased origin

**Effect**:
A bonus or penalty applied to the player for a duration or a number of charges, such as a blessing, a potion or the XP boost.
_Avoid_: buff, sphere (for timed bonuses)

**Active set**:
The spheres and effects the player is in at a moment, each with when it started and when it ends.
_Avoid_: memberships, flags

**Effect group**:
A set of effects of which only a limited number can be active at once, such as the blessings (one by default).

**Blessing limit**:
How many blessings can be active at once; reaching it refuses a new blessing until the player chooses which one to replace.

**Consumable**:
An item that applies an effect when used; the item and the effect are separate things.

**Pouch**:
The equipped container whose potions are the only ones usable during combat; it is locked while combat runs.
_Avoid_: potion bag, quick slots

**Failure outcome**:
What happens when applying an effect fails; by default nothing, with the cost still consumed.

## Policy

**Policy rule**:
A sphere's or effect's statement that an action on a selection of things is allowed or denied; a denial wins unless it is
overridable and an allow lifts it.
_Avoid_: permission, context rule

**Deny**:
A policy rule that switches an action off for its selection, such as the Elder Isle denying blessings.
_Avoid_: forbid, block (for rules)

**Overridable deny**:
A deny that another sphere, effect or mod may lift with an allow; a deny that is not overridable is final (Ironman).

**Allow**:
A policy rule that lifts an overridable deny for its selection; it never lifts a final deny.

**Action**:
Something the player or the engine does that the policy is asked about, such as buying, trading or applying a modifier.

**Selector**:
The description of which things a policy rule covers: a table, keys, tags, modifier sources or modifier kinds, minus
named exceptions.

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
The longest stretch of time away that offline settlement pays out; by default there is none.

**Offline efficiency**:
The share of time away that offline settlement pays out; the authors set a base and the save's own modifiers raise or
lower it, above 100% too.

**Clock kind**:
Whether a reset, limit or event window follows game time or real time; chosen per category by the authors.
_Avoid_: wall mode, real-time flag

**Real time**:
The time of the world outside the game, from the device or a trusted server; used for saves, real-time resets and time away.
_Avoid_: wall clock (in player-facing text)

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
_Avoid_: randomness (for the setting)

**Chaos intervention**:
A roll, driven by entropy, that makes a weighted table yield more than one outcome; neutral, neither for nor against the player.
_Avoid_: luck intervention, bonus roll, double drop

**Reinforcement**:
An extra enemy that joins a fight after the current one, from chaos intervention or from luck.
_Avoid_: ambush (two enemies at once, not modelled)

**World seed**:
The seed daily generation (quests, guild, inn, mercenaries) starts from; the save's own unless the host supplies a shared one.

## Luck

**Luck**:
How much chance rolls lean toward an entity; positive helps it, negative harms it. Any entity has it: the player, an enemy,
a territory.
_Avoid_: fortune

**Anti-luck**:
A dampener that shrinks the influence of luck, good or bad, on both sides of a roll.

**Net luck**:
The luck of one side of a roll minus the luck of the other, limited to the luck maximum.

**Territory**:
A place with its own luck and modifiers, such as a dungeon, the tower or a blessed area; its modifiers can target itself, the
player or the enemies in it.
_Avoid_: zone, area (for this concept)

## Integrity

**Integrity**:
The verdict on whether a save can be trusted: verified, unverified or tampered; anything less than verified loses Ironman.
_Avoid_: anti-cheat (for the verdict)

## Content

**Typed ID**:
The key of a content entry together with the kind of entry it names (item, skill, enemy, ...).
_Avoid_: string key, raw key
