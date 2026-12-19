# Skills — rules

Rules, formulas and data tables of the domain as implemented by the SDK, with links to the proposals they came from.

> Status: pure rules (roadmap phase 2) implemented in `if-core::skills` and `if-core::modifiers::tool`.

## XP curve and levels

Proposal: [xp-table](../../proposals/skills/xp-table.md). Code: `skills::xp`, `skills::xp_table`.

- Levels run 1 to `MAX_LEVEL` = 99 (`Level` is a clamped newtype). XP is `u64`.
- Total XP needed to be at level `n`: `XP(n) = floor(1/4 * sum_{k=1}^{n-1} floor(k + 300 * 2^(k/7)))`, so level 1 is 0 XP and
  level 99 is 13 034 431 XP.
- The values are a committed literal table (identical integers on every platform); a test regenerates them from the formula
  and compares them with the Android fixture.
- `level_for_xp` is a binary search; `xp_to_next_level`, `next_level_threshold` and `progress_fraction` (0..=1, `f32`) derive
  from the same table. At the cap the remaining XP is 0 and the progress is 1.

## Tool efficiency

Proposal: [tool-efficiency](../../proposals/skills/tool-efficiency.md). Code: `modifiers::tool`.

- Tool tiers: skill levels `[1, 15, 30, 55, 70, 85]`; `tier_index(level)` is the last tier at or below the level.
- The rule is scope-driven: it reads an item's `tool_efficiency` modifiers scoped to the skill being worked. A global
  `tool_efficiency` gets no tier bonus.
- Efficiency of one item: the product of its `Mul` entries for the skill (in `f32`); when the resource has a required level,
  each tier the tool is above the resource's tier adds `0.25`: `base * (1 + 0.25 * diff)` for `diff > 0`. A tool below the
  resource is not penalised.
- A heirloom acts as the tier its wielder can wield (the wielder's level in the heirloom's skill, capped at 85).
- `craft_duration_efficiency` applies only to smithing and cooking (recipe level) and firemaking (log level): the product of the
  equipped tools' efficiencies, 1.0 otherwise.
- `tool_modifiers` returns the same numbers as `Gear` `Mul` terms for the modifier stack; `gear_modifiers` leaves those entries
  out so nothing is counted twice.
