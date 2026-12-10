# Blessings — rules

Rules, formulas and data tables of the domain as implemented by the SDK, with links to the proposals they came from.

> Status: draft. Only coin and XP attribution is implemented (in `if-core::modifiers`); blessing effects themselves are planned.

## Coin and XP attribution

Proposal: [coin-bonus-attribution](../../proposals/blessings/coin-bonus-attribution.md). Code: `modifiers::attribution`.

- `attribute_coins(combined, terms)` splits a coin bonus between sources. `terms` are the per-source `f32` `Mul` factors in source-rank order;
  source `i` gets `trunc(combined * P_i) - trunc(combined * P_{i-1})` with `P_i` the `f32` running product. The total is
  `trunc(combined * P_n)`, equal to what the settlement pays, and `combined + sum(portions) == total`.
- For (blessing, pet) this is Android's `splitCoinBonus`: the pet portion is the remainder and carries the cross term (`1000 x 1.5 x 1.25`
  gives blessing 500, pet 375).
- `ModifierSource::Pet` has rank 35 (provisional) between Blessing 30 and Prestige 40. The blessing and pet terms are meant to be
  `Origin::Purchased` (inert for ironmen) and not active on the Elder Isle, where only ruby sigils multiply coins.
  Decided 2026-12-08, not built yet: `Origin` goes away; the Ironman and Elder Isle spheres decide this through policy rules, and the
  blessing becomes an effect (see the [glossary](../glossary.md) and the coin-bonus-attribution decision log).
- `blessing_xp_percent` is 0 for an ironman or on the Isle, else `round((church_mult - 1) * 100)` in `f32` (`1.05` shows 5).
