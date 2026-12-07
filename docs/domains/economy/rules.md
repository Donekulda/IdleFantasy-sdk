# Economy — rules

Rules, formulas and data tables of the domain as implemented by the SDK, with links to the proposals they came from.

> Status: Phase 1 implemented for the Mercantile ladder and the sigil quantity helper in `if-core::economy`. Shops, prices and drops are later phases.

## Mercantile trading

Proposal: [mercantile-perks](../../proposals/economy/mercantile-perks.md). Code: `economy::mercantile`.

- Tiers at levels 20, 40, 60, 80 and 99; each gives 5 percentage points, up to 25.
- `trade_pct(level)` is the percentage the shop buy price drops and the sell price rises; `next_tier_level` is the next level that
  improves it, or none once maxed.

## Sigil loot quantity

Proposal: [sigil-scaled-qty](../../proposals/economy/sigil-scaled-qty.md). Code: `economy::sigil`.

- `sigil_scaled_qty(qty, mult, u)`: `scaled = qty * mult`, `whole = trunc(scaled)`, one extra item when `u < scaled - whole` (strict), result
  `max(whole + extra, qty)`. The roll `u` in `[0, 1)` is an argument; the engine will draw it from the seeded `Rng` for every item whose
  multiplier is not 1, in item-id order, also for whole multiples.
- `qty` is `u32` and the final addition saturates; an infinite multiplier gives `u32::MAX`, NaN gives `qty`.
- Not covered yet: the statistical 15% case (needs the Phase 3 `Rng`), the stones themselves and their multipliers (see the
  [sockets and sigils proposal](../../proposals/core/sockets-and-sigils.md)).
