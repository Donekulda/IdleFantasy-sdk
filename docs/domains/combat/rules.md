# Combat — rules

Rules, formulas and data tables of the domain as implemented by the SDK, with links to the proposals they came from.

> Status: implemented (roadmap phase 2) for heirlooms and the Infinite Tower in `if-core`. Fighting itself (damage, hit chance)
> comes with the simulators (roadmap phase 4).

## Heirloom items

Proposal: [heirloom-stats](../../proposals/combat/heirloom-stats.md). Code: `modifiers::heirloom`. All arithmetic is `f32`, in
Kotlin's operation order, so saved Android items resolve to the same numbers.

- An heirloom levels on its own XP with the XP curve of skills; XP is capped at the level 99 threshold.
- Scale fraction: `((item_level - 1) / 98) * (clamp(skill_level, 1, 85) / 85)`. Below skill level 85 the item is weakened
  proportionally (`GATE_LEVEL` = 85).
- Each stat runs from `heirloom_base` (item level 1) to the plain field (item level 99): `round(base + (max - base) * f)`. Optional
  stats scale only when the entry has them. `base`/`max` modifiers become fixed values the same way.
- `resolve` returns the item untouched (no copy) for a non-heirloom. `heirloom_for_skill` is derived from content, not hard-coded.

## Infinite Tower

Proposal: [tower-scaling](../../proposals/combat/tower-scaling.md). Code: `sim::tower`. Tiers and scaling parameters are content
(`tower.json`).

- Floor 0 counts as floor 1. Spawns come from the last tier starting at or below the floor.
- Recommended level: `min(floor * per_floor, cap)` (2 and 200 in the shipped content).
- Scaling progress: 0 up to `start_floor`, then `(clamp(floor, start + 1, end) - start) / (end - start)`.
- HP multiplier `1 + progress * hp_extra`; stat multiplier `1 + progress * stat_extra` (shipped: from floor 100 up to 250, HP up
  to x10, stats up to x1.3).
- `scale_enemy`: HP (at least 1), attack and strength bonuses and the four defences are multiplied and truncated toward zero; levels
  stay. Below the scaling start the enemy is returned unchanged.
- Strength label: `round((hp_mult - 1) * 100)`.

## Armour recipes

Proposal: [light-armour](../../proposals/combat/light-armour.md). Code: `if-content` validator rules V24 and V25.

- V24 (error): every crafting recipe of kind `ranged_armour` or `magic_armour` has an equipment entry with the same key, the recipe's
  `combat_style`, a head, body, legs or boots slot and an offence bonus above 0 for that style (56 pieces in the shipped content).
- V25 (warning): every input of an armour or `material` recipe has a source: an enemy drop, a dungeon rare drop, gathering or thieving
  loot, a tree log, a rune or a crafting recipe.
- The two damage comparisons of Android's `LightArmorTest` (ranger in serpentskin and mage in arcane robes out-damage plate) wait for
  the combat simulator.
