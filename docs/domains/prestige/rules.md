# Prestige — rules

Rules, formulas and data tables of the domain as implemented by the SDK, with links to the proposals they came from.

> Status: implemented (roadmap phase 2) in `if-core::skills::prestige` and `skills::prestige_boosts`. The prestige source in
> the modifier stack (`Mul(1 + pct/100)`) is not wired yet (roadmap phase 6).

## Points

Proposal: [prestige-points](../../proposals/prestige/prestige-points.md). Code: `skills::prestige`.

- Prestiging a skill at the level cap (XP at least that of level 99) awards exactly `BASE_POINTS` = 3; below the cap, 0. XP banked
  past the cap earns nothing extra.
- `award_points(earned, xp, cap)`: `earned + points_for_xp(xp)`, limited to `cap` when `cap > 0` (a cap of 0 means no purchasable
  nodes and no limit, as in Android).
- `LEGACY_POINTS_PER_LEVEL` = 3 is the constant for Android's one-time v1.14.0 migration; the migration itself belongs to the
  save importer (roadmap phase 7).

## Boosts

Proposal: [prestige-boosts](../../proposals/prestige/prestige-boosts.md). Code: `skills::prestige_boosts`.

Input is `PrestigeProgress` (owned nodes, points earned, per-skill prestige count, race, ironman), not the Android player flags.

- **Active nodes:** the first `prestige` nodes of each automatic path, plus the owned nodes of each bought path, in tree order.
  Prerequisites are checked when buying, not here; race only limits the point cap (ironman).
- **Effect total:** per path the largest value among its active nodes, summed over the paths. 0 when nothing applies.
  `effect_totals` returns every skill and effect in one pass.
- **Spent points:** the cost of the owned nodes of bought paths (owned ids on automatic paths are ignored, which refunds legacy
  purchases). **Unspent** = earned minus spent, saturating.
- **Point cap:** the cost of every node of every bought path; for an ironman only the nodes open to the race. No tree: 0.
- **Auto tier count:** the length of the longest automatic path.
- **Has reward:** a skill without a tree always rewards; otherwise `(cap > 0 and earned < cap)` or prestige count below the auto
  tier count.
- **Flow multiplier:** after `elapsed_ms` of an uninterrupted streak, the interval is `max(60 - interval_reduction, 10)` minutes;
  each full interval adds `flow_rate` percent, capped at 100 percent: `1 + pct / 100` (`f64`).
- **Cape scaling:** per skill, the whole-number total, kept only above 1.
