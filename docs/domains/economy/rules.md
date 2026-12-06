# Economy — rules

Rules, formulas and data tables of the domain as implemented by the SDK, with links to the proposals they came from.

> Status: Phase 1 implemented for the Mercantile ladder in `if-core::economy`. Shops, prices and drops are later phases.

## Mercantile trading

Proposal: [mercantile-perks](../../proposals/economy/mercantile-perks.md). Code: `economy::mercantile`.

- Tiers at levels 20, 40, 60, 80 and 99; each gives 5 percentage points, up to 25.
- `trade_pct(level)` is the percentage the shop buy price drops and the sell price rises; `next_tier_level` is the next level that
  improves it, or none once maxed.
