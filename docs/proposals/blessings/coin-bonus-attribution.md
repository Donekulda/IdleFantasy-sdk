# Proposal: Coin bonus attribution (`splitCoinBonus`) and blessing XP percent (`blessingXpPercent`)

- **Decision:** implemented
- **Fidelity:** faithful (numbers) / adapted (placement: pure attribution functions beside the modifier stack, not inside it)
- **Reference:** IdleFantasy-android @ `acb5e303`

## Origin

- **Source:**
  - `app/src/main/kotlin/com/fantasyidler/ui/viewmodel/HomeViewModel.kt:137-145` (`splitCoinBonus`, issue #1941)
  - `app/src/main/kotlin/com/fantasyidler/ui/viewmodel/SkillsViewModel.kt:1656-1661` (`blessingXpPercent`, issue #1941)
  - inputs of the first: `HomeViewModel.kt:758-760` and `:1687-1689` (the blessing and pet multipliers),
    `app/src/main/kotlin/com/fantasyidler/repository/ChurchRepository.kt:50-53,60-63` (`coinMultiplier`, `effectiveMagnitude`),
    `app/src/main/kotlin/com/fantasyidler/repository/PlayerRepository.kt:1762-1764` (`gooseCoinMultiplier`);
  - tests: `app/src/test/kotlin/com/fantasyidler/ui/viewmodel/BonusAttributionTest.kt:16-58`.
- **Kind:** ViewModel logic (two small `internal` pure functions; the multipliers they split are repository logic).
- **Purpose:** the Collect dialog showed the Golden Goose pet's coins as "+X from blessing" because both bonuses were folded
  into one multiplier (`HomeViewModel.kt:760`). `splitCoinBonus` reports the blessing and the pet portion separately without
  changing the total. `blessingXpPercent` gives the "+N% blessing" label on skill rows, and 0 where the blessing does not
  apply (ironman, Elder Isle).
- **Behaviour:**
  1. `splitCoinBonus(combined: Long, blessingMult: Float, petMult: Float): Pair<Long, Long>` (`HomeViewModel.kt:141-145`):
     - `total = (combined.toDouble() * (blessingMult * petMult)).toLong()`: the `Float * Float` product is formed in `f32`,
       widened to `Double`, multiplied, truncated toward zero (`toLong`: NaN gives 0, saturating at the `Long` range);
     - `blessing = (combined.toDouble() * blessingMult).toLong() - combined` (the blessing alone, `f32` widened, truncated);
     - result `(blessing, total - combined - blessing)`: the pet portion is the remainder, so
       `combined + blessing + pet == total` always, and the total equals what the dialog displays
       (`displayedCoins`, `HomeViewModel.kt:884,1866`, built from `blessingCoinMult = blessingChurch * pet` in `f32`,
       `:760,1689`). Consequence of the remainder rule: the pet portion also carries the blessing-times-pet interaction term
       and any truncation difference, so it is not equal to the pet alone applied to `combined` (verified by arithmetic, not by a test).
     - No clamping: with multipliers `>= 1` both portions are `>= 0`; for multipliers `< 1` they could be negative (`unverified`,
       no such source exists in Android: blessing coin magnitude and the goose pet only add).
  2. `blessingXpPercent(isIronman, isIsle, churchMult: Float): Int` (`SkillsViewModel.kt:1660-1661`):
     `0` when ironman or isle, else `((churchMult - 1) * 100).roundToInt()` in `f32`. The `roundToInt` matters: `1.05f - 1 = 0.04999995`
     and `* 100 = 4.999995`; truncation would give 4, rounding gives the displayed 5 (`BonusAttributionTest.kt:56-57`).
     `Float.roundToInt` rounds half up (`Math.round`) and **throws** `IllegalArgumentException` on NaN (only `toInt`/`toLong` map
     NaN to 0). NaN is unreachable here (the church multiplier is `1f` or `1f + finite`); Rust `f32::round() as i32` maps NaN to 0,
     a documented deviation at an unreachable edge.
  3. Wiring of the inputs: `blessingChurchCoinMult` and `petCoinMult` are both `1.0f` for an ironman
     (`HomeViewModel.kt:758-759`, `:1687-1688`); the pet multiplier is `1 + boostPercent / 100` as `Double`, narrowed with
     `.toFloat()` (`PlayerRepository.kt:1762-1764`); the blessing coin multiplier is `1f + magnitude * prayerCapeMult`
     (`ChurchRepository.kt:50-53,60-62`). The XP percent is fed `ChurchRepository.xpMultiplier(...)`, which is `1f` without an
     active XP blessing (`:40-43`). The coin multipliers are not gated at these (mainland collect) lines, but the Isle has its own collect path
     (`PlayerRepository.applyElderMultiSkillResults`, about `:365-395`): Isle payouts **do** carry coins, multiplied by the ruby
     Sigil Stones only (`(coinsGained * bonuses.coinMult).toLong()`, `:389`); blessing and pet never apply there ("walled off from
     mainland bonuses"). Mainland coins are `coinsGained * blessingMult * sigils.coinMult` (`:1262`).
- **Inputs / data:** `combined` (session coin sum, `acc.combinedCoins`), the two `Float` multipliers; `PlayerFlags.ironman`,
  `onElderIsle`, the active blessing (`blessings.json`, `PlayerFlags.activeBlessingKey/ExpiresAt`), `OwnedPet` list.
- **State & side effects:** none; the results land in `SessionSummary.coinBlessingBonus` / `coinPetBonus` (`HomeViewModel.kt:211,213,
  939-940,1903-1904`) and `SkillsUiState.blessingXpPct` (`SkillsViewModel.kt:102,265`).
- **Callers:** `HomeViewModel.kt:885` (collect dialog), `:1867` (worker session summary), `SkillsViewModel.kt:265` (skill rows).
  Rendering: `ui/screen/HomeScreen.kt:293-302,460-469` (`church_blessing_bonus`, `pet_coin_bonus` rows, shown when `> 0`),
  `ui/screen/SkillsScreen.kt:780-851,985,1091-1110` (`skills_blessing_bonus`).
- **Platform coupling:** none in the two functions. The surrounding code reads `System.currentTimeMillis()` inside
  `ChurchRepository.activeBlessing` (`:36`) and uses Hilt/Room for the flags.

## Proposal

- **Target:** `if-core`, module `modifiers`, new submodule `modifiers::attribution` (`crates/if-core/src/modifiers/attribution.rs`)
  next to `stack.rs`; one new source variant `ModifierSource::Pet` in `modifiers::stack` (rank between Blessing 30 and Prestige 40,
  e.g. 35; the rank only decides trace order, because both terms are `Mul`). The blessing source and the Goose pet source that
  produce the terms belong to the blessings and pets proposals; this unit needs only their output.
- **Replaces:**
  - **Adoption step:** step 3 ("collect/settlement and modifiers"; the adoption path is described in `docs/design/bindings.md`, whose step numbering is
    `unverified` here). Before it the SDK needs the Blessing
    source (church blessing -> `Coins` and `Xp` terms) and a Pet source (Goose -> `Coins` term), the settlement of coins, and a
    session summary view. Until then the Kotlin functions stay as they are.
  - **Removed from Android:** `splitCoinBonus` (`HomeViewModel.kt:137-145`) and `blessingXpPercent`
    (`SkillsViewModel.kt:1656-1661`); the local derivations `blessingChurchCoinMult`, `petCoinMult`, `blessingCoinMult`,
    `displayedCoins` and the `coinBlessingBonus/coinPetBonus` computation (`HomeViewModel.kt:758-760,884-885,1687-1689,1866-1867`);
    `ChurchRepository.coinMultiplier/xpMultiplier/effectiveMagnitude` (`:40-63`, multiplier part only, as in `core/modifiers.md`);
    `PlayerRepository.gooseCoinMultiplier` (`:1762-1764`). No JSON asset moves (`blessings.json` is already SDK content).
  - **Stays in Android:** the Compose rows (`HomeScreen.kt`, `SkillsScreen.kt`) and their strings (`church_blessing_bonus`,
    `pet_coin_bonus`, `skills_blessing_bonus`); `SessionSummary` and `SkillsUiState` as UI state (their two fields are now filled
    from the SDK view); the blessing purchase/activation flow; expiry notification (driven by `next_wakeup()`).
  - **Kotlin-facing surface:** coarse, data only. Coins attribution is part of the collect result; the XP percent is part of a
    skill-row view (no per-function calls). Sketch as UniFFI would generate it:

```kotlin
// package uniffi.if_ffi
data class CoinAttribution(
    val combined: Long,        // coins before the bonuses
    val total: Long,           // displayed total == combined + sum of portions
    val portions: List<SourcePortion>,
)
data class SourcePortion(val source: ModifierSource, val coins: Long)   // BLESSING first, then PET (rank order)
// ModifierSource gains PET (see core/modifiers.md)

data class BlessingXpView(val skill: String, val percent: Int)           // 0 for ironman / Elder Isle

class Engine {
    fun collectSummary(sessionIds: List<String>): CollectSummary        // contains CoinAttribution; part of step 3 collect
    fun skillRows(): List<SkillRowView>                                 // contains BlessingXpView / blessingXpPct
}
```

  - **Call-site changes:**
    - `HomeViewModel.kt:885` and `:1867`: `coinBlessingBonus = attribution.portion(BLESSING)`, `coinPetBonus = attribution.portion(PET)`,
      `displayedCoins = attribution.total`; the multiplier locals at `:758-760,1687-1689` disappear.
    - `SkillsViewModel.kt:265`: `blessingXpPct = rowView.blessingXpPct` (the ironman/isle guard moves into the SDK).
    - `HomeScreen.kt`, `SkillsScreen.kt`: unchanged (they read `SessionSummary` / `SkillsUiState`).
    - `BonusAttributionTest.kt`: the four tests call `splitCoinBonus` / `blessingXpPercent` directly (`internal`); they become
      cross-implementation parity tests against the SDK-backed wrapper (see Parity tests).
  - **Behaviour change for players:** none for a faithful port: same totals, same portions, same percent labels. The only
    watched point is float display: `1.05f` must show 5% (see Deviations 3).
  - **Data migration:** none. The inputs are existing flags and pet data; nothing is stored. `import_android_export` is not
    needed for this unit.
- **Shape:** pure functions on `f32` multipliers; the stack supplies the per-source values and the trace.

```rust
// if-core/src/modifiers/attribution.rs
/// One source's share of a bonus, in the consumer's integer unit.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SourcePortion { pub source: ModifierSource, pub amount: i64 }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoinAttribution { pub combined: i64, pub total: i64, pub portions: Vec<SourcePortion> }

/// Generalises Android `splitCoinBonus` to N sources. `terms` are the resolved per-source `Mul` factors of kind `Coins`,
/// in source-rank order (Blessing, then Pet, then later sources). With `P_i` the `f32` running product of the first `i` factors
/// (`P_0 = 1.0`), `portion_i = trunc(combined as f64 * P_i as f64) - trunc(combined as f64 * P_{i-1} as f64)`, so
/// `combined + sum(portions) == trunc(combined as f64 * P_n as f64) == total` for any number of sources. For two sources this is
/// Kotlin's pair: the blessing portion is `trunc(c * b) - c`, the pet portion is the remainder and carries the cross term.
pub fn attribute_coins(combined: i64, terms: &[(ModifierSource, f32)]) -> CoinAttribution { todo!() }

/// Android `blessingXpPercent`: 0 for ironman or Elder Isle, else `((mult - 1.0) * 100.0).round()` in `f32`.
pub fn blessing_xp_percent(ctx: &ModifierContext, church_mult: f32) -> i32 { todo!() }
```

- **Engine integration:** `Engine::collect*` (step 3) builds the `Coins` stack with `Blessing` and `Pet` `Mul` terms
  (both with `Origin::Purchased`, so an ironman context skips them with no stack change: Android zeroes the blessing and the
  Goose pet for ironmen, `HomeViewModel.kt:758-759`; the name is a quirk, since the Goose pet is earned via the Monument and the
  pet source docs must say so). Both terms carry `on_elder_isle = false`, so an Isle payout keeps only the ruby Sigil terms
  (`core/sockets-and-sigils.md`) and its blessing and pet portions are 0. The terms are built in `f32` exactly as Android does
  (blessing `1f + magnitude * cape`; pet `((1.0 + pct / 100.0) as f32)`), widened losslessly into `Op::Mul(f64)` and cast back
  with `as f32` in `attribute_coins` (a round-trip test checks `(x as f64) as f32 == x`). The settlement calls `attribute_coins` with the per-source factors and fills the collect summary
  (`CoinAttribution`); the Skills view calls `blessing_xp_percent` with the `Xp` Blessing term. Events: none of its own. State
  touched: none.
- **Content:** none new. Blessing magnitudes stay in `blessings.json`; the pet boost percent comes from pet state.
- **Determinism & time:** no RNG. No clock: blessing expiry is decided when the terms are built with the engine's `now`
  (`core/modifiers.md` Deviation 6), unlike `ChurchRepository.kt:36`. Arithmetic: `f32` for the multiplier product and the
  blessing-only factor, `f64` for the multiplication with `combined`, `as i64` truncation (Rust `as` saturates and maps NaN to 0,
  as Kotlin `toLong`).
- **Text:** none. The SDK returns `ModifierSource` and amounts; the client maps `BLESSING` to `church_blessing_bonus` and `PET` to
  `pet_coin_bonus` (labels built from `modifier_source_<name>` keys, `core/modifiers.md`).
- **Persistence:** none.
- **Deviations:**
  1. **Per-source portions for N sources instead of a fixed pair.** `splitCoinBonus` returns exactly (blessing, pet); the SDK
     returns `Vec<SourcePortion>` computed by the prefix-product rule in Shape, so later coin sources (ruby Sigils, prestige, gear)
     get a row without a new function. The cross term and truncation difference go to the later-ranked source of each pair. With
     only blessing and pet active the numbers equal Android's pair, e.g. `(1000, 1.5, 1.25)` gives total 1875, blessing 500, pet 375.
     Cost: the Kotlin wrapper reads `portion(BLESSING)` and `portion(PET)`.
  2. **Attribution lives beside, not inside, `ModifierStack::resolve`.** The stack composes in `f64` and rounds to 9 decimals
     (`core/modifiers.md` Deviation 4), which cannot reproduce Android's `f32` product and truncation byte for byte. The resolved
     stack value is used for the Bonuses screen; the collected total and portions use the `f32` terms. Cost: two code paths over
     the same terms, covered by a test that they agree to within the 9-decimal rounding.
  3. **Display percent uses rounding, kept from Android** (not a change): `f32` `((m - 1) * 100).round()`; Rust `f32::round` rounds
     half away from zero, Android half up; they differ only for negative ties and `m >= 1` always holds here.
  4. **Pet becomes a `ModifierSource`.** Android hides the pet as a second `Float` multiplier; the SDK names it in the stack.
     Cost: `ModifierSource` (a `#[non_exhaustive]` enum) gains `Pet`, and the generated Kotlin enum gains `PET`.
- **Alternatives:**
  - **Compute portions from the `f64` stack** and accept one-unit drift: simpler, one path; rejected because the
    #1941 test demands a byte-identical total.
  - **Keep the pair `(blessing, pet)`** as the SDK signature: closest to Android, no growth path for new coin sources.
  - **Attribute by marginal contribution** (each source applied alone, remainder to interaction): fairer to the pet when both are
    active, but changes today's displayed numbers; rejected for the faithful port, possible later.
  - **Leave the Isle/ironman guard in Kotlin**: smaller SDK surface, but it duplicates the guard that `resolve` already owns.
- **Parity tests:** the tests of `BonusAttributionTest.kt` (named below) must pass against the SDK-backed wrapper; the SDK gets
  the same cases in Rust.
  - `pet-only bonus is not attributed to blessing` (`:17-23`): `(1000, 1.0f, 1.1f)` gives blessing `0`, pet `100`.
  - `blessing-only bonus carries no pet portion` (`:26-31`): `(1000, 1.1f, 1.0f)` gives `100` and `0`.
  - `split preserves today's displayed total` (`:34-49`): for `(1000,1.0,1.0)`, `(1000,1.0,1.1)`, `(1000,1.5,1.0)`, `(1000,1.5,1.25)`,
    `(999,1.37,1.1)`, `(0,1.5,1.1)`: `combined + blessing + pet == (combined as f64 * (blessing * pet) as f64) as i64`
    with the product formed in `f32`.
  - `isle and ironman run predictions at base blessing percent` (`:52-58`): isle -> 0, ironman -> 0, `1.5f` -> 50, `1.05f` -> 5.
  - Additional Rust tests: a seeded sweep of 100,000 `(combined, blessing, pet)` triples against a literal `f32`/`f64` port of the
    Kotlin expression, exact equality; NaN and `i64` saturation edges equal Kotlin's `toLong`; `attribute_coins` with an empty
    term list returns total `combined` and no portions; the Android reference results are generated once from the Kotlin function
    and checked into the SDK test fixtures (`unverified` until generated).

## Decided (2026-12-07)

- **`ModifierSource::Pet` has rank 35**, provisional until the pets proposal (it only orders the trace; both terms are `Mul`).
- **The pet term is `Origin::Purchased`**, which reuses the stack's ironman rule with no stack change; the naming quirk is documented.
- **Isle coins.** The Isle pays coins; only ruby Sigils apply there (see Origin, behaviour 3). Blessing and Pet terms are
  `on_elder_isle = false`.
- **N-source attribution** by the prefix-product rule (Deviation 1); `blessing_xp_percent` is unchanged.
- **Content and `f32`.** Terms are built in `f32` and widened into the stack (see Engine integration); blessing magnitudes
  (`blessings.json`) and the pet percent must parse to the same `f32` as Kotlin's `Float` deserialisation; a content test checks it.
- **Reference results** for the sweep test are still to be generated from the Kotlin function (`unverified` until then).

## Still to do when implemented

- `docs/proposals/core/modifiers.md` (add `Pet`, mention attribution); `docs/design/engine-api.md` (the collect summary view
  carries `CoinAttribution`); `docs/domains/glossary.md` ("attribution"); `docs/domains/blessings/rules.md` (exists; it does not
  yet mention coins, ironman or the Isle).

## Decision log

- `2026-12-07` — open: proposal written against Android `acb5e303` (issue #1941). Inventory read from the cited lines; the
  isle coin behaviour and the generated Kotlin reference fixtures are `unverified`.
- `2026-12-07` — open questions answered by the authors (see Decided). Review fixes applied: line numbers, Kotlin NaN behaviour of
  `roundToInt`, the pet/ironman wording (`Origin::Purchased`), the Isle coin path, N-source attribution, `f32` term construction.
- `2026-12-07` — implemented: `if-core::modifiers::attribution` (`attribute_coins` for N sources, `blessing_xp_percent`) and `ModifierSource::Pet` (rank 35).
  The four `BonusAttributionTest` cases are in `crates/if-core/tests/android_parity.rs`. Wiring the terms into a settlement (step 3) and the
  Kotlin reference sweep fixtures are still to do.
- `2026-12-08` — the `Origin::Purchased` naming quirk is superseded: the ironman exclusion of the blessing and pet terms becomes a policy
  rule of the Ironman sphere (`core/spheres-and-effects`, to come), and `blessing_xp_percent` asks that policy instead of its own
  `ironman || on_elder_isle` check. The blessing itself becomes an effect (one active per effect group). Decision value unchanged.
