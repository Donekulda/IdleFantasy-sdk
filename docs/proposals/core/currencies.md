# Proposal: Currencies (coins, Slayer points, carnival tickets, Elder essence), costs, grants, quotes and limits

- **Decision:** open
- **Fidelity:** adapted (balances, rounding and price arithmetic are kept; storage, the cost/grant model, price quoting and
  limit windows are redesigned; every difference is listed under Deviations)
- **Reference:** IdleFantasy-android @ `acb5e303`

## Origin

Android has no "currency" concept. Four real balances are spread over four storage places, each with its own spend code,
and prices are computed in ViewModels and handed to the repository as plain numbers. This proposal documents all of it,
because the SDK replaces it with one model.

### Balances today

| Balance | Where it lives | Type | Earn | Spend |
|---|---|---|---|---|
| coins | `Player.coins` column (`app/src/main/kotlin/com/fantasyidler/data/model/Player.kt:43-44`) | `Long` | `addCoinsUnlocked` (`repository/PlayerRepository.kt:578-583`); session collect adds `coinsGained * coinBlessingMult * sigils.coinMult` (`PlayerRepository.kt:1262`); Isle collect adds `coinsGained * bonuses.coinMult` (`:389-395`); quest, guild, story, seasonal, tower and refund paths call `addCoins` (`QuestsViewModel.kt:264,282,292`, `GuildDetailViewModel.kt:138,168`, `StoryRepository.kt:90`, `SeasonalEventRepository.kt:344`, `TowerViewModel.kt:625-659`, `HomeViewModel.kt:1359,1406,1817`) | `spendCoinsUnlocked` (`PlayerRepository.kt:623-629`), `buyItem` (`:1092-1107`), race change (`:983-996`), `activateXpBoost` (`:1302-1326`), mercenaries, inn, trade routes, monument, town, house, seasonal bounty reroll (see Callers) |
| Slayer points | `PlayerFlags.slayerPoints: Int` (`data/model/PlayerModels.kt:161-162`) | `Int` | task completion: `sum(taskPoints * slayerPointsMultiplier)` truncated per task (`repository/SlayerRepository.kt:203-209` single chain, `:246-254` multi-task); `taskPoints = max(3, slayerLevel / 5)` (`:143`); multiplier `1 + SLAYER_POINTS_PCT / 100` (`repository/BoostRepository.kt:219-220`) | skip task 30 (`SlayerRepository.kt:99,267-282`), shop item (`:288-294`), shop XP lamp (`:302-313`) |
| carnival tickets | inventory item `carnival_ticket` | `Int` in the inventory map | `CarnivalRepository.awardTickets` (`repository/CarnivalRepository.kt:55-58`, called at `ui/viewmodel/CarnivalViewModel.kt:292,332,395,459,510,573`); Carnival simulator output `mapOf("carnival_ticket" to tickets)` (`simulator/CarnivalSimulator.kt:48`); Monument "touch" boon `mapOf("carnival_ticket" to 10)` (`repository/MonumentRepository.kt:47`) | `redeemForItem`, `redeemForXp` consume the item (`CarnivalRepository.kt:24-52`); prices in `app/src/main/assets/data/carnival_prizes.json` (`ticket_cost`) |
| Elder essence | inventory item `elder_essence` | `Int` in the inventory map | Isle session loot; scaled by the Amethyst sigil multiplier `essenceMult` (`PlayerRepository.kt:350-358`) | `ElderIsleShopViewModel.buyBundle` consumes it (`ui/viewmodel/ElderIsleShopViewModel.kt:54-64`); HomeScreen reads `inventory["elder_essence"]` (`ui/screen/HomeScreen.kt:694,1086,1206`) |

Things that look like currencies but are not (kept as they are, decision D27):

- **Prestige points** are derived, never stored as a balance: `prestigePointsEarned[skill] - spentPoints(trees, flags, skill)`,
  floored at 0 (`data/model/PlayerModels.kt:207-210`, `simulator/PrestigeBoosts.kt:110`). See `prestige/prestige-points.md`.
- **Seasonal tokens** are per-event counters `seasonalTokensByEvent[event.id]`, capped at the event's `tokenGoal`
  (`repository/SeasonalEventRepository.kt:424-427`, issue #1786 in the comment) and never spent; reward tiers only require
  `tokens >= tier.tokens` and record a claim (`:336-359`).
- **race_change_token**, **ancient_sigil**, **ancient_treasure** are inventory items with item-specific logic
  (`PlayerRepository.kt:979-992` token; `:544-574` treasure opens for `TREASURE_COIN_MIN..MAX` = 150..400 coins each and a
  `0.25` gem chance, constants `:1756-1759`).
- **`PlayerFlags.guildReputation`** is a legacy map that nothing reads any more (`data/model/PlayerModels.kt:126`,
  `repository/GuildRepository.kt:62,76`).

### The `"coins"` pseudo-item

Loot tables and simulators emit coins as an inventory-style entry `"coins": n` next to real items
(`app/src/main/assets/data/enemies.json` and others, 972 occurrences of the strings `carnival_ticket`, `elder_essence` or
`"coins"` over 13 data files). The collect code strips it out of the item map and routes it to the column:
`towerAllItems.remove("coins")` (`ui/viewmodel/HomeViewModel.kt:1003`), `elderItems.remove("coins")` (`:1056`, `:1212`),
`its.remove("coins")` for boss, dungeon and thieving (`:1105`, `:1287`, `:1403`, `:1720`, `:1770`, `:1814`). The id is also
listed as an unsellable item in the auto-sell protection set (`repository/GameDataRepository.kt:395-399`:
`coins`, `rune_essence`, `carnival_ticket`, `race_change_token`, `ancient_treasure`).

### Spend and earn rules in code

- `addCoinsUnlocked(amount)`: `require(amount >= 0)`, `newCoins = (coins + amount).coerceAtMost(Long.MAX_VALUE)`
  (`PlayerRepository.kt:578-583`). The clamp is a no-op: `Long + Long` wraps before it. Same at `:568`.
- `spendCoinsUnlocked(amount)`: `require(amount >= 0)`; `if (coins < amount) return false`; subtract (`:623-629`). Atomic because
  every caller holds `playerMutex`; there is no transaction across the coin write and the thing bought (callers call spend,
  then grant, then write flags, e.g. `SeasonalEventRepository.kt:373-386`, `MonumentRepository.kt:77-80`).
- `buyItem(itemKey, qty, priceEach: Int)` charges `priceEach.toLong() * qty` for whatever price the **caller** passes
  (`PlayerRepository.kt:1092-1107`). `sellItem` pays the caller's `priceEach` (`:1116`). Nothing in the repository checks that the
  caller's price equals the displayed price. Slayer and Elder Isle shops pass `cost` from UI constants the same way
  (`SlayerViewModel.kt:296-331` `showLampPicker(xpAmount, cost)`, `buyEquipment(itemKey, cost)`;
  `ElderIsleShopViewModel.kt:54`).
- Item spend: `consumeItemsUnlocked` checks every item first, then removes (all or nothing; `PlayerRepository.kt:523-536`).
- Slayer points: no helper; each site does `if (flags.slayerPoints < cost) return false` then `copy(slayerPoints = ... - cost)`
  (`SlayerRepository.kt:271-273,290-291,304-305`).
- Mixed costs are separate calls: race change is `RACE_CHANGE_COST_COINS = 10_000_000L` **or** one `race_change_token`
  (`PlayerRepository.kt:979-998`, constants `:1745-1746`); the Night Market charges `offer.coinCost`
  (`SeasonalEventRepository.kt:373`, data `seasonal_events.json`); the XP boost costs `XP_BOOST_COST = 2_500_000L`
  (`PlayerRepository.kt:1738`).

### Price arithmetic (ViewModel code)

All in `ui/viewmodel/ShopViewModel.kt` unless noted:

1. **Buy price** `discountedPrice(entry) = (entry.price * mercantileBuyDiscount()).toInt().coerceAtLeast(1)` (`:338-339`).
   `mercantileBuyDiscount() = (1f - MercantilePerks.tradePct(level) / 100f - capeBonus).coerceAtLeast(0.50f)` (`:341-345`),
   all `Float`; `capeBonus = resolveCapeMultiplier("mercantile", ...) - 1f` (`:350-362`).
2. **Sell price** `sellPriceFor(itemKey)` (`:238-336`):
   - `marketPrice` = the first marketplace entry for the key outside the `Capes` category (`:241-244`, `CAPES_CATEGORY` `:699`).
   - `basePrice` from a heuristic over the key name and data: equipment by slot and material tables (`:247-270`, capes
     `max(5, maxReq * 3)` at `:249-252`), construction and armour material tables (`:275-276`, `:708` onward), arrow shafts and tips,
     arrows, bars, gems by rarity, `potion`/`pearl`/`log`/`ore`/`cooked`/`raw_`, fish, crops (`max(5, seedCost / 4)`), bones, scales,
     horns, hides, silk, feathers, wool, runes, else 5 (`:271-327`).
   - `base = max(basePrice, max(1, marketPrice / 3))` when a market price exists (`:330`).
   - `result = (base * mercantileSellBonus(level) * sellPriceMult).toInt().coerceAtLeast(1)`, where `mercantileSellBonus` is a `Float`
     `1f + tradePct / 100f + capeBonus` (`:347-348`) and `sellPriceMult` a `Double` `1 + SELL_PRICE_PCT / 100`
     (`:101,152`, `repository/BoostRepository.kt:223-224`). The first product is a `Float` (`Int * Float`), widened to `Double`
     for the second.
   - Clamp to the current buy price: `buyPrice = (marketPrice * mercantileBuyDiscount()).toInt().coerceAtLeast(1)`,
     `result = min(result, buyPrice - 1).coerceAtLeast(1)` (`:334-335`). This is the "selling never turns a profit" rule.
3. **Blessing bone cost** `discountedBoneCost = (boneCostFor(blessing) * costMult + 0.5).toInt().coerceAtLeast(1)` (round half up,
   `Double`; `repository/ChurchRepository.kt:65-67`); `boneCostFor` is a prayer-level ladder 10..300 (`:69-81`);
   `costMult = max(0.5, 1 - BLESSING_COST_PCT / 100)` (`BoostRepository.kt:195-197`).
4. **Boss coin soft cap.** `rollBossCoinSoftCap(bossKey)` counts won kills per boss per game day; the first
   `BOSS_FULL_COIN_KILLS_PER_DAY = 3` pay full coins, later ones `BOSS_COIN_SOFT_CAP_MULT = 0.25`
   (`PlayerRepository.kt:636-643`, constants `:1752-1754`). The counter is `bossCoinKillsByBoss` keyed by the `bossCoinDay`
   stamp, `gameDay(resetHour)` = `yyyymmdd` with a 0-based month, device time zone, rolling over at `dailyResetHour`
   (`:662-666`). It is only rolled when the boss was won, and the base coins are taken **before** the multiplier:
   `(base * mult).toLong()` (`ui/viewmodel/HomeViewModel.kt:1103-1109`); the later multipliers (blessing, sigil) apply at the
   repository collect (`PlayerRepository.kt:1262`). The remaining full-coin kills are displayed from
   `bossFullCoinKillsLeft` (`:656-660`, `ui/screen/BossInfoSheet.kt:84`).
5. **Seasonal boss tokens**: at most `BOSS_TOKENS_PER_DAY = 25` per game day (`SeasonalEventRepository.kt:320-327,420`).
6. **XP boost**: refused while active, and refused when `now < weeklyQuestRepo.nextResetMs(xpBoostLastPurchaseAt, dailyResetHour)`
   (one purchase per weekly reset, Monday at the reset hour; `PlayerRepository.kt:1297-1326`), result enum
   `XpBoostPurchaseResult` (`:95`).
7. Fixed coin prices outside shops: hire costs, trade-route `coin_cost`, building tiers, house tiles (`coin_cost`, `HouseCostTier.coins`),
   mercenary `hire_cost`, crop `seed_cost`, rune `essence_cost`, `marketplace.json` `price` (all listed in the folding table
   below).

### Callers (up)

- Coins spend: `HouseRepository.kt:690`, `MercenaryRepository.kt:62`, `MonumentRepository.kt:77,94`, `SeasonalEventRepository.kt:295,373`,
  `TownRepository.kt:232`, `InnViewModel.kt:104`, `MercantileViewModel.kt:148,189` (refunds `:178,215`), `HomeViewModel.kt:1538`
  (refunds `:1548,1592,1620,1941,1956`), `CombatViewModel.kt:1149`, `SkillsViewModel.kt:1076,1107`, `ShopViewModel` via
  `buyItem`/`sellItem`/`sellItemsBulk` (`PlayerRepository.kt:1092,1116,1150`) and `activateXpBoost` (`ShopViewModel.kt:622-623`).
- Slayer points: `SlayerViewModel.kt:178` (display), `:296-331`; `SlayerRepository.kt` as above.
- Tickets: `CarnivalViewModel.kt:200` (balance), `CarnivalScreen.kt:154,287,1082`.
- Essence: `ElderIsleShopViewModel.kt`, `HomeScreen.kt:694,1086,1206`.
- Tests (all under `app/src/test/kotlin/com/fantasyidler/`): no test covers `sellPriceFor`, `discountedPrice`, `discountedBoneCost`,
  `rollBossCoinSoftCap`, the seasonal token cap or the shop catalogues (searched `app/src/test`). Tests that touch coins only
  indirectly: `repository/PlayerMutexCoverageTest.kt:102` (probes `activateXpBoost(1_000L, 0L)`),
  `repository/SaveRoundTripTest.kt`, `repository/SaveSlotIntegrationTest.kt`, `repository/SaveSlotSwitchTest.kt` (save slots carry
  `coins`), `repository/HouseBillTest.kt`, `repository/TownRepositoryDiscountTest.kt`, `simulator/MercantileSimulatorTest.kt`,
  `ui/viewmodel/SellOldEquipmentTest.kt` (which items to sell, not their price), `ui/screen/SlayerShopLabelsTest.kt` (labels only).
  What each asserts about coins was not read in full: `unverified`.

### Hard-coded catalogues

- **Slayer shop** `private val SHOP_ITEMS` in `ui/screen/SlayerScreen.kt:80-88`: `xp_lamp_small` 50 points (10 000 XP),
  `xp_lamp_large` 200 (50 000 XP), `slayer_helm` 400, `abyssal_whip` 300, `slayer_platebody` 350, `slayer_platelegs` 250,
  `slayer_plateskirt` 250. The skip cost 30 is a separate constant (`SlayerRepository.kt:99`). Equipment is refused when already
  owned (`SlayerViewModel.kt:327-330`), lamps open a skill picker (`:296-322`).
- **Elder Isle shop** `val catalog = listOf(ShopEntry(...))` in `ui/screen/ElderIsleShopScreen.kt:58-...`: Elder Bones bundle (20 for
  50 essence), Sacred Wood bundle (5 for 100), Ancient Sigil (1 for 500), then sigil stones at 300 each (Ruby, Sapphire, Emerald,
  Topaz and others; the rest of the list was not read: `unverified`). Names and descriptions are English literals in code, not
  string resources.
- **Carnival prizes**: `assets/data/carnival_prizes.json` (`ticket_cost`, `type` `equipment|pet|xp_lamp`, `xp_amount`), loaded by
  `CarnivalRepository.prizes` (`:16-18`).
- **Marketplace**: `assets/data/marketplace.json` (`price`, `stock`, `mercantile_level_required`). `stock` is parsed
  (`data/json/MarketplaceData.kt:23-30`) but no code reads `stockCount` (searched all of `app/src/main`), so it is never
  enforced.

### Platform coupling

Room (`players` row: `coins` column, `inventory` and `flags` as JSON strings, written together by `playerDao.upsert`),
`playerMutex` (the only atomicity), `Calendar.getInstance()` and `System.currentTimeMillis()` for the day and week windows
(`PlayerRepository.kt:663,1305`), Android string resources for shop text, Compose screens.

## Proposal

- **Target:** `if-content` (new tables `currencies.json` and `shops.json`, types `CurrencyId`, `Cost`, `Grant`, `Limit`, validator rules)
  and `if-core` (new module `economy::wallet`, `economy::quote`, `economy::limits`; `economy::mercantile` already exists). The
  `Wallet` lives in `GameState` next to `inventory` (`docs/sdk/state-model.md`: `coins: u64` becomes `wallet: Wallet`; `slayer.points`
  and the tickets in `economy` move into it). Design drafts that need a follow-up edit are listed under Open questions.

### Decided design (2026-12-07)

All items below were accepted by the authors before this document was written; they are the proposal, not questions.

- **D27** Only real balances are currencies: `coins`, `slayer_points`, `carnival_ticket`, `elder_essence`. Not currencies: prestige
  points (stay derived), seasonal tokens (stay per-event counters), sigils, `race_change_token`, `ancient_treasure` (stay items).
- **D28** A `currencies.json` content table (key, display name, scope `global | elder_isle`, optional cap, `loot_scalable`) and a
  typed `CurrencyId`. No ironman flags on currencies.
- **D29** A `Wallet` (`CurrencyId -> u64`) next to the inventory. Tickets and essence leave the inventory. Loot entries whose key is a
  currency settle into the wallet, as Android already does for `"coins"`. The Android save import maps the inventory items and
  `Player.coins` / `slayerPoints` into the wallet.
- **D30** Amounts are `u64`. Earning saturates at the cap (or `u64::MAX`). Spending is checked and atomic (all or nothing).
- **D31** Not implemented in the Phase 2 branch. Designed for content (Phase 1 style), state (Phase 3), engine (Phase 5).
- **D32** `Cost` is a list of parts that must **all** be paid (`Currency(id, amount)` or `Item(key, qty)`). An offer has a list of
  **alternative** costs (race change: `[Item race_change_token x1]` or `[Currency coins 10_000_000]`). The existing `price`,
  `coin_cost`, `ticket_cost`, `hire_cost`, `seed_cost`, Night Market `coin_cost` and rune `essence_cost` fold into `Cost` through a
  legacy reader (the way the legacy gear fields fold into `GearModifier`).
- **D33** `Grant` is a `Currency` or an `Item` with an amount `Fixed(n)` or `Range(min, max)`; it replaces quest `rewards.coins`, pet
  arena `reward_coins`, trade-route `coin_ranges`, enemy and thieving `coins_min/max` and seasonal tier `coins`. Loot drops of
  currency keys settle into the wallet.
- **D34** One generic error `NotEnough { part, need, have }` replaces `NotEnoughCoins`; it covers items too.
- **D36** Ironman rules attach to **sources** (`Origin::Purchased` on modifier terms; an `ironman_allowed` flag on shops and offers),
  never to currencies.
- **D37** A generic `shops.json`: shops with offers (alternative costs, grants, `ironman_allowed`, requirements, limit). The Slayer
  and Elder Isle shops move into it first; the marketplace, carnival prizes and the Night Market fold in later as separate steps.
- **D38** The engine computes a `Quote` (final amounts after price modifiers, floors and clamps). It is the single source of prices:
  the view shows the quote, the spend command charges exactly it, and a stale quote makes the command fail.
- **D39** Rounding mode and minimum live in `KindSpec`: Buy and Sell price truncate with minimum 1; Blessing cost rounds half up with
  minimum 1. (Today `KindSpec` has bounds and leaves rounding to callers, `crates/if-core/src/modifiers/kind.rs:20-27`.)
- **D40** `sell_value` becomes a content field on items, generated once from Android's heuristic (`ShopViewModel.kt:238-330`) and
  required by the validator for sellable items; a parity test compares the generated table with Android's function.
- **D41** Invariant: sell price `<=` current buy price `- 1`, enforced in the quote and covered by a property test.
- **D42** `Limit { window: Daily | Weekly | Lifetime, count, on_exceed: Block | Scale(f) }`; counters live in state; window
  boundaries come from the `Clock` port and the player's daily reset hour (Android `dailyResetHour`), not `yyyymmdd` stamps. Mappings:
  seasonal boss tokens = `Daily 25 Block`; XP boost = `Weekly 1 Block`; boss coins = `Daily N Scale(BOSS_COIN_SOFT_CAP_MULT)`;
  offer stock = `Lifetime n Block`.
- **D43** Views of limited offers and grants show `LimitStatus { used, count, resets_at }`.
- **D44** A `Scale` limit applies to the base grant first (truncated); modifiers (blessing, pet, sigil) apply after it. This matches
  Android: `base * softCapMult` truncated at `HomeViewModel.kt:1108`, then the multipliers at collect (`PlayerRepository.kt:1262`).
- **D45** A limit counter increments when the grant is **settled** (a won kill, at collect).
- **D46** (2026-12-07, second round; all accepted) Offers carry a closed `OfferEffect` enum for non-item grants and an optional
  `max_owned` requirement; `buy_discount: bool` per offer decides the Mercantile discount; non-shop sinks carry their own `Cost`
  fields; elder isle currencies are hidden from the mainland wallet view; `loot_scalable` is fixed per currency (see Shape). The
  detail is under "Decided (2026-12-07)" at the end of this document.
- **D47** **At this stage there is no debt mechanic.** A player can never spend more than they have: every spend is checked and
  atomic and fails with `NotEnough { part, need, have }` with nothing changed; balances never go negative. See Out of scope below.

### Out of scope of this proposal

- **Debt, overdraft, negative balances.** Not designed, not prepared in the types: no signed amounts, no negative `Grant` or
  `CostPart` values, no overdraft or credit-limit fields on `Wallet` or `CurrencyData`. A debt mechanic is a far-future ToDo to be
  designed separately; `Wallet::spend` is the single place where it would be added.
- A generic `ViewQuery` implementation (recorded as a requirement, built in Phase 5).
- Anything in the Phase 2 branch: nothing of this proposal is built there (D31).
- The marketplace, carnival prizes and Night Market shop steps (one proposal each), prestige points and seasonal tokens (D27).
- Enforcement of `marketplace.json` `stock` (ignored for now, see Decided).

### Shape

```rust
// if-content: schema/currency.rs  (table `currencies.json`, one row per currency)
pub struct CurrencyId(Key);                    // typed key, equals the JSON key

pub struct CurrencyData {
    pub doc: String,                           // author-facing English documentation, required (V55); never shown to players
    pub display_name: TextRef,                 // never a string (content-and-text)
    pub scope: CurrencyScope,                  // Global | ElderIsle
    pub cap: Option<u64>,                      // earning saturates here; None = u64::MAX
    /// Loot multipliers (the generic sigil "loot" scope, `core/sockets-and-sigils.md`) apply to loot entries of this key.
    pub loot_scalable: bool,
}
pub enum CurrencyScope { Global, ElderIsle }
```

```jsonc
// content/currencies.json (base layer)
{ "coins":          { "doc": "Main money. Multiplied by blessing, pet and ruby sigils; not loot-scalable (ruby uses the Coins kind).", "display_name": "currency.coins",          "scope": "global",     "loot_scalable": false },
  "slayer_points":  { "doc": "Earned from slayer tasks, spent in the Slayer shop.",                                                  "display_name": "currency.slayer_points",  "scope": "global",     "loot_scalable": false },
  "carnival_ticket":{ "doc": "Carnival prize money; scaled by the Emerald sigil when rolled as Collect loot.",                        "display_name": "currency.carnival_ticket","scope": "global",     "loot_scalable": true  },
  "elder_essence":  { "doc": "Elder Isle money; only chargeable in Isle shops; Amethyst sigil target.",                               "display_name": "currency.elder_essence",  "scope": "elder_isle", "loot_scalable": true  } }
```

Decided values: `coins = false`, `slayer_points = false`, `carnival_ticket = true`, `elder_essence = true`. `coins` is `false`
because coins have their own modifier kind (`ModifierKind::Coins`, blessing and sigil terms, `crates/if-core/src/modifiers/kind.rs:42`);
Android also strips coins out of the item map before `scaleLootWithSigils` (`HomeViewModel.kt:1003`). Android scales `elder_essence`
by `essenceMult` (`PlayerRepository.kt:352`) and any other key, tickets included, by `lootMult` (`:355`) when they come through a
session item map. **Scaling applies only to loot rolled by a Collect settlement, never to `Grant`s or awards** (quest rewards,
minigame results via `awardTickets`, the Monument touch boon): this matches Android, where `awardTickets` does not scale. Whether every
ticket source outside the Carnival simulator output goes through the session item map was not checked: `unverified`.

```rust
// if-content: schema/cost.rs
pub enum CostPart {
    Currency { id: CurrencyId, amount: u64 },
    Item { key: ItemId, qty: u32 },
}
/// Every part must be paid.
pub struct Cost(pub Vec<CostPart>);            // non-empty (validator)

pub enum Amount { Fixed(u64), Range { min: u64, max: u64 } }
pub enum GrantPart {
    Currency { id: CurrencyId, amount: Amount },
    Item { key: ItemId, amount: Amount },      // item amounts must fit u32 (validator)
}
pub struct Grant(pub GrantPart);

pub enum LimitWindow { Daily, Weekly, Lifetime }
pub enum OnExceed { Block, Scale(f64) }        // Scale: factor in [0, 1) applied to the base grant, truncated
pub struct Limit { pub window: LimitWindow, pub count: u32, pub on_exceed: OnExceed }

// if-content: schema/shop.rs  (table `shops.json`)
pub struct ShopId(Key);  pub struct OfferId(Key);
pub struct ShopData {
    pub doc: String,                           // author-facing English documentation, required (V55)
    pub display_name: TextRef,
    pub realm: Realm,                          // Mainland | ElderIsle; an elder_isle currency is only chargeable in an ElderIsle shop
    pub ironman_allowed: bool,                 // default for the offers below
    pub offers: KeyMap<OfferId, OfferData>,
}
pub struct OfferData {
    pub doc: String,                           // author-facing English documentation, required (V55)
    pub display_name: TextRef,
    pub costs: Vec<Cost>,                      // ALTERNATIVES; the client picks an index, at least one entry
    pub grants: Vec<Grant>,                    // all granted together
    pub ironman_allowed: Option<bool>,         // None = the shop's value
    pub requires: Requirement,                 // ADR 0002 gate
    pub limit: Option<Limit>,
    pub effect: Option<OfferEffect>,           // non-item grant, closed enum (Decided 1)
    pub max_owned: Option<u32>,                // requirement: refused while the player owns this many of the granted item
    pub buy_discount: bool,                    // Mercantile BuyPrice stack applies to the coin parts; default false (Decided 4)
}
/// Closed set; a new effect is a code change, not content.
pub enum OfferEffect {
    XpLamp { amount: u64 },                    // skill chosen by the client at purchase
    GrantPet, SkipSlayerTask, SkipBountyCooldowns, SkipMinigameCooldown,
    // ... completed when the carnival and Night Market steps are written
}
```

`max_owned` is a **requirement** (checked at quote and buy time against the current inventory), not a `Limit`: a lifetime limit would
also block re-buying after the item is lost or sold. The Slayer equipment offers use `max_owned = Some(1)` (`SlayerViewModel.kt:327`).

```rust
// if-core: economy/wallet.rs
pub struct Wallet(BTreeMap<CurrencyId, u64>);  // missing key = 0
impl Wallet {
    pub fn get(&self, id: &CurrencyId) -> u64;
    /// Saturates at the currency's cap (or `u64::MAX`); returns the amount actually added.
    pub(crate) fn earn(&mut self, id: &CurrencyId, amount: u64, content: &Content) -> u64;
    /// All-or-nothing over every part of `cost` (currencies and items), or `NotEnough` with the first failing part.
    pub(crate) fn spend(&mut self, inv: &mut Inventory, cost: &Cost) -> Result<(), NotEnough>;
}

// if-core: economy/quote.rs
pub struct Quote {
    pub offer: OfferId,
    pub alternative: usize,                    // index into OfferData::costs
    pub cost: Cost,                            // final amounts: modifiers applied, floors and clamps respected
    pub grants: Vec<QuotedGrant>,              // Fixed or Range after limit scaling (D44)
    pub limit: Option<LimitStatus>,
}
pub struct LimitStatus { pub used: u32, pub count: u32, pub resets_at: Option<Timestamp> } // None for Lifetime
pub struct QuotedGrant { pub part: GrantPart, pub scaled: bool }

pub struct SellQuote { pub lines: Vec<SellLine>, pub total: u64 }
pub struct SellLine { pub item: ItemId, pub qty: u32, pub unit: u64, pub buy_ref: Option<u64> }

pub fn quote_offer(state: &GameState, content: &Content, offer: &OfferId, alternative: usize, now: Timestamp)
    -> Result<Quote, QuoteError>;
pub fn quote_sell(state: &GameState, content: &Content, items: &[(ItemId, u32)]) -> Result<SellQuote, QuoteError>;

/// Single price function used by the quote (rounding from KindSpec, D39).
pub fn buy_unit_price(list: u64, buy_mult: f64) -> u64;       // truncate, min 1
pub fn sell_unit_price(base: u32, sell_mult: f64, buy_cap: Option<u64>) -> u64; // truncate, min 1, <= buy_cap - 1 (D41)

// if-core: economy/limits.rs
pub struct LimitCounter { pub used: u32, pub window_end: Option<Timestamp> } // window_end frozen when the counter opens
```

`KindSpec` gains the rounding mode (D39):

```rust
pub enum Rounding { Truncate, HalfUp }
pub struct KindSpec { /* base, unit, min, max as today */ pub rounding: Rounding, pub min_result: Option<u64> }
// BuyPrice, SellPrice: Truncate, min 1.  BlessingCost: HalfUp, min 1.  Coins: Truncate (grant scaling), min 0.
```

```rust
// if-core: error (D34)
pub struct NotEnough { pub part: NotEnoughPart, pub need: u64, pub have: u64 }
pub enum NotEnoughPart { Currency(CurrencyId), Item(ItemId) }
```

### Behaviour

1. **Earn.** A settlement (collect, claim, quest reward, touch boon) computes the amounts, then calls `Wallet::earn` once per currency.
   Loot maps are split by key: a key that is a `CurrencyId` goes to the wallet, everything else to the inventory (generalises
   `HomeViewModel.kt:1003,1056,1105`). The cap (when set) clamps; the saturated remainder is not carried over. Today no currency has a
   cap, so the effect is `u64::MAX` saturation only.
2. **Spend.** `spend` checks every part (currency balance, item count), then mutates. On failure it returns `NotEnough` for the first
   failing part in `Cost` order and nothing changes (generalises `consumeItemsUnlocked`, `PlayerRepository.kt:523-536`, to
   currencies; replaces the check-then-write sequences at `:983-996`, `SlayerRepository.kt:271-273`).
3. **Quote.** `quote_offer` picks `costs[alternative]`, applies the `BuyPrice` stack (Mercantile ladder, cape, prestige, floor 0.5) to
   the **coin** parts of **shop** offers only (the Android floor `max(..., 0.50f)` applies to marketplace prices, not to
   hire or build costs; which parts take the discount is `buy_discount: bool` per offer in `OfferData`, default `false`, set for
   the marketplace in its later step). Non-coin parts and parts of offers without it are quoted as authored. Then it evaluates the
   limit (block, or scale the grants), the requirement, and the ironman flag (`ironman_allowed`).
4. **Commands.** `Command::Buy { offer, alternative, expected: Cost, qty }` recomputes the quote, compares `expected` with
   `quote.cost * qty` and fails with `QuoteChanged { current: Quote }` on any difference; otherwise it spends and grants atomically.
   `Command::Sell { items, expected_total }` does the same for sells. This replaces `buyItem(itemKey, qty, priceEach)` trusting the
   caller's `priceEach` (`PlayerRepository.kt:1092`). A server-style revision counter was rejected: a value comparison is stateless
   and survives an FFI round trip (see Alternatives).
5. **Limits.** `Limit` counters live in `GameState` keyed by `(OfferId | GrantSourceId)`. A `Daily` window ends at the next daily reset
   (the `ResetClock` of `docs/sdk/state-model.md` principle 3, frozen at creation so a time zone change cannot shorten it); `Weekly`
   at the next weekly reset (Monday at the reset hour, `docs/sdk/sessions-and-time.md` lines 87-92); `Lifetime` never. A counter
   whose `window_end <= now` is read as 0 and reset on the next increment. The counter is incremented when the grant is settled
   (D45), so a lost boss fight never consumes a soft-cap slot (matches `HomeViewModel.kt:1104`, where `rollBossCoinSoftCap` is only
   called when `won`).
   - boss coins: grant source = the boss, `Limit { Daily, 3, Scale(0.25) }`: kills 1-3 pay `base`, kill 4 and later
     `trunc(base * 0.25)` (D44: truncation before blessing and sigil). Matches `PlayerRepository.kt:642` and `HomeViewModel.kt:1108`.
   - seasonal boss token: `Limit { Daily, 25, Block }` on the token grant (`SeasonalEventRepository.kt:320-327`).
   - XP boost: `Limit { Weekly, 1, Block }` on the offer (`PlayerRepository.kt:1308`). The "already active" check stays a requirement of
     the boost effect, not a limit.
6. **Sell value.** `sell_value: Option<u32>` on every item (content, D40). `sell_unit_price(base, mult, buy_cap)` =
   `trunc(base_f32 * trade_bonus_f32) as f64 * sell_mult`, truncated, min 1, then `min(result, buy_cap - 1).max(1)` (D41), where
   `buy_cap` is the current discounted market price when the item is sold in a market and `None` otherwise (`ShopViewModel.kt:330-335`).
   The Android `max(basePrice, marketPrice / 3)` step is baked into `sell_value` by the generator, not evaluated at runtime.

### Engine integration

- **Commands** (sketch of the additions to `Command` in `docs/sdk/engine-api.md`, to be added there when this is accepted):

```rust
pub enum Command {
    // economy (replaces `Buy { item, qty }` and `Sell { items }`; the item-only forms become offers of the marketplace shop)
    Buy { shop: ShopId, offer: OfferId, alternative: u8, qty: u32, expected: Cost },
    Sell { items: Vec<(ItemId, u32)>, expected_total: u64 },
    // `Spend` is the same atomic wallet operation (`Wallet::spend`) for non-shop sinks (monument, town, house, mercenary, bounty
    // reroll); those commands call it internally, it is not a client command. Their `Cost` lives on their own content rows, no ShopId.
    // `Wallet::spend` is the only place a future debt mechanic would be added (D47); no signed types now.
}
pub enum CommandError {
    NotEnough(NotEnough),                       // D34, replaces NotEnoughCoins { need, have }
    QuoteChanged { current: Quote },            // D38
    LimitReached { status: LimitStatus },
    IronmanBlocked, RequirementNotMet(/* ... */),
}
```

- **Events:** `Event::CurrencyChanged { id, delta: i128, balance: u64 }` is not proposed (too chatty: the collect summary and the
  view already carry it); settlements put wallet gains into their existing summary (`CollectSummary.currencies`). One new notice:
  `Notice::LimitReached`. Whether this notice is wanted at all is not decided (see Open questions).
- **Views:**

```rust
v.wallet();                                  // WalletView { balances: Vec<(CurrencyId, u64)> }; `elder_isle` currencies are hidden (visible = false) on the mainland
v.shop(shop_id, query: ViewQuery);           // ShopView { offers: Vec<OfferView> }, each OfferView carries its Quote(s) and LimitStatus
v.sell_quote(&[(ItemId, u32)]);              // SellQuote
```

- **ViewQuery requirement (recorded here, built in Phase 5):** exactly **one** generic view query,
  `ViewQuery { sort: Vec<(SortKey, Direction)>, filter: Vec<Filter> }`, shared by every list view (inventory, shop offers, quest log,
  pets, ...). Each list declares the `SortKey` and `Filter` values it supports; an unsupported key is a `QueryError`. The user's choice
  is **client state and never saved** in `GameState`. It is unrelated to the canonical RNG draw order of settlement (sorted by item id,
  fixed; see `economy/sigil-scaled-qty.md`). Nothing in this proposal depends on it; the shop view only names the requirement.
- **State touched:** `GameState.wallet`, `GameState.limits: BTreeMap<LimitKey, LimitCounter>`, the inventory (for item cost parts and
  grants).

### Content

- New tables `currencies.json` and `shops.json` (base layer). They follow the layer rules of
  `docs/proposals/core/content-types.md` and ADR 0002; text fields are `TextRef`s.
- `shops.json` initial rows (D37), converted from the hard-coded Kotlin catalogues:
  - `slayer` (realm `Mainland`, `ironman_allowed = true`): `xp_lamp_small` cost `[[Currency slayer_points 50]]`; `xp_lamp_large` 200;
    `slayer_helm` 400; `abyssal_whip` 300; `slayer_platebody` 350; `slayer_platelegs` 250; `slayer_plateskirt` 250
    (`ui/screen/SlayerScreen.kt:81-87`). Equipment grants `Item key x1`.
  - `elder_isle` (realm `ElderIsle`): `elder_bone` x20 for 50 essence, `sacred_wood` x5 for 100, `ancient_sigil` x1 for 500, stones x1 for
    300 (`ElderIsleShopScreen.kt:58-...`; the full list is copied from the file when the content is written).
- Later steps, one proposal each: marketplace (`marketplace.json`), carnival prizes (`carnival_prizes.json`, tickets), Night Market
  (`seasonal_events.json` `night_market`).
- `items.json` gains `sell_value` (D40). The generator is a one-off Kotlin-or-Rust tool that evaluates `sellPriceFor`'s `basePrice`
  stage over every item key of the shipped content. It is not part of the shipped SDK.

### Legacy folding table

A legacy reader runs once on the merged content, like `crates/if-content/src/legacy.rs` for gate fields: the old fields stay in
the schema as documented inputs, and the converted `Cost` / `Grant` is what the engine reads. Types are the current schema types.

| Old field | Schema location (type) | Android JSON / source | Becomes |
|---|---|---|---|
| `MarketplaceItem.price` | `if-content/src/schema/economy.rs:20` (`u32`) | `marketplace.json` | `Cost[Currency coins price]`, `buy_discount = true` |
| `MarketplaceItem.stock` | `economy.rs:21` (`Stock`) | `marketplace.json` | **Ignored for now** (Decided 2): Android never enforces it (see Origin). It folds into `Limit { Lifetime, n, Block }` only after the number of `Limited` entries in the shipped data has been checked (to-do) |
| `CarnivalPrize.ticket_cost` | `economy.rs:57` (`u32`) | `carnival_prizes.json` | `Cost[Currency carnival_ticket n]` |
| `TradeRouteData.coin_cost` | `economy.rs:83` (`u32`) | `trade_routes/*.json` | `Cost[Currency coins n]` |
| `TradeRouteData.coin_ranges` | `economy.rs:85` (`KeyMap<u32, CoinRange{u32,u32}>`) | `trade_routes/*.json` | `Grant[Currency coins Range]` per level key |
| `TownBuildingTierData.coin_cost` | `economy.rs:100` (`u64`) | `buildings.json` | `Cost[Currency coins n, Item materials...]` (coin cost and `materials` become one `Cost`) |
| `HouseTileDef.coin_cost` | `economy.rs:150` (`u64`) | `house_tiles.json` | `Cost[coins n, Item materials...]` |
| `HouseCostTier.coins` | `economy.rs:174` (`u64`) | `house_tiles.json` `rooms`, `expansion` | `Cost[coins n, Item materials...]` |
| `QuestRewards.coins` | `quests.rs:33` (`u32`) | `quests.json` | `Grant[Currency coins Fixed(n)]` |
| `GuildQuestRewards.coins` | `quests.rs:64` (`u32`) | `guild_quests.json`, `guild_daily_quests.json` | `Grant[Currency coins Fixed(n)]` |
| `BossCommonLoot.coins_min/max` | `combat.rs:165-166` (`u32`) | `bosses`, `raid_bosses.json` | `Grant[Currency coins Range]` with a daily scale `Limit` per boss (D42) |
| enemy `coins` entries in drop tables | pseudo-item `"coins"` in loot maps | `enemies.json` | `Grant[Currency coins ...]` (the key is a `CurrencyId`; no change in the file needed, only in the reader) |
| `ThievingNpcData.coins_min/max` | `skills.rs:188-189` (`u32`) | `thieving` data | `Grant[Currency coins Range]` |
| `CropData.seed_cost` | `skills.rs:210` (`u32`) | `crops.json` | `Cost[Currency coins n]` (also feeds the sell heuristic, `ShopViewModel.kt:317`; folded into `sell_value`) |
| `RuneData.essence_cost` | `combat.rs:437` (`u32`) | `runes.json` | **Not a currency.** It is the item `rune_essence` per rune craft (`UNLISTED_ITEMS` keeps it). Folds into `Cost[Item rune_essence n]` only if the recipe model adopts `Cost`; otherwise unchanged |
| `MercenaryData.hire_cost` | `combat.rs:463` (`u64`) | `mercenaries.json` | `Cost[Currency coins n]` |
| `ArenaTrainer.reward_coins` | `world.rs:175` (`u64`) | `pet_arena.json` | `Grant[Currency coins Fixed(n)]` |
| `SeasonalRewardTierData.coins` | `seasonal.rs:127` (`u64`) | `seasonal_events.json` | `Grant[Currency coins Fixed(n)]` |
| `NightMarketOfferData.coin_cost` | `seasonal.rs:143` (`u64`) | `seasonal_events.json` | `Cost[Currency coins n]`; `limit: Option<u32>` becomes `Limit { Lifetime, n, Block }`; `effect` becomes an `OfferEffect` (Decided 1) |
| Slayer `SHOP_ITEMS.cost` | Kotlin `SlayerScreen.kt:80-88` | hard-coded | `shops.json` `slayer` offers (see Content) |
| Elder Isle `ShopEntry.cost` | Kotlin `ElderIsleShopScreen.kt:58-...` | hard-coded | `shops.json` `elder_isle` offers |
| `PrestigeNodeData.cost` | `world.rs:303` (`u32`) | `prestige_paths.json` | **Unchanged** (prestige points are not a currency, D27) |
| `RACE_CHANGE_COST_COINS`, `RACE_CHANGE_TOKEN_ITEM` | Kotlin `PlayerRepository.kt:1745-1746` | constants | offer `race_change` with `costs: [[Item race_change_token x1], [Currency coins 10_000_000]]` |
| `XP_BOOST_COST`, weekly limit | Kotlin `PlayerRepository.kt:1738,1308` | constants | offer `xp_boost_48h`, `costs: [[coins 2_500_000]]`, `Limit { Weekly, 1, Block }` |
| `BOUNTY_REROLL_COST`, `BOSS_TOKENS_PER_DAY` | Kotlin `SeasonalEventRepository.kt:420-421` | constants | offer cost `[coins 50_000]`; `Limit { Daily, 25, Block }` |
| `SLAYER_SKIP_COST` | Kotlin `SlayerRepository.kt:99` | constant | offer in the `slayer` shop with `grants: []` and `effect: SkipSlayerTask` |

The `u32`/`u64` mix of the existing fields disappears from the engine: a `CostPart::Currency` is always `u64`, a `CostPart::Item`
always `u32`. The legacy reader widens `u32` to `u64` (lossless) and rejects an item quantity that does not fit `u32`.

### Validator rules

Ids continue after V25 (V24 and V25 are the light-armour rules, implemented in `crates/if-content/src/validate.rs`, see
`docs/proposals/combat/light-armour.md`). Checked 2026-12-07 against `docs/`: V26-V35 collide with nothing; `core/sockets-and-sigils.md`
continues with V36-V41. The `max_owned` and `buy_discount` fields need no rule of their own beyond V27 (an offer has a cost):

| Id | Severity | Rule |
|---|---|---|
| V26 | error | A `Cost` or `Grant` names an unknown currency (not in `currencies.json`). |
| V27 | error | A `Cost` has no parts, or an offer has no alternative costs. |
| V28 | error | A `Grant` amount is invalid: `Range` with `min > max`; an item amount does not fit `u32`; a `Fixed` or `Range` is all zero. |
| V29 | error | A shop item (an item that is a marketplace entry or sellable) has no `sell_value`. Warning for items sold only through `Sell` that no shop lists: they still need one, but mods may leave it out and then cannot be sold (`sell_value: null` = unsellable, explicit). |
| V30 | error | A currency key is also an item key in `items.json` or `UNLISTED_ITEMS` (`crates/if-content/src/schema/registry.rs:43-49` loses `coins` and `carnival_ticket` there; they are currencies now). |
| V31 | error | A cost currency of scope `elder_isle` appears in an offer of a `Mainland` shop (or the reverse for a grant of a non-loot source: warning). Together with the hidden mainland wallet view this keeps isle currencies out of mainland shops (Decided 5). |
| V32 | error | `Limit.count == 0`, or `Scale(f)` with `f` not finite or outside `[0, 1)`. |
| V33 | warning | A buy offer's sell-back is not below its buy price: for every item with both `sell_value` and a marketplace price, `sell_value * max_possible_sell_mult >= price * min_possible_buy_mult`. Shows the D41 clamp is the only thing preventing a coin loop. |
| V34 | error | `ironman_allowed = false` on a shop while an offer inside it sets `true`, or the shop is the only source of an item that a quest of an ironman-allowed path requires (the second half is not computable from content alone and is not part of the rule: `unverified` need). |
| V35 | error | `cap < any single authored Grant` for that currency, or a `cap` of 0. |

### Determinism & time

- No randomness in the quote. `Grant::Range` is rolled by the settlement from the session RNG in the canonical draw order (the same
  `Range` draws Android makes with `Random.nextLong`, e.g. `PlayerRepository.kt:553` for treasure; seeded now, so replays are
  stable). Quotes show the range, never a rolled value.
- Window boundaries come from the `Clock` port (`now`, `utc_offset_at`) and the daily reset hour, frozen per counter (D42).
  `gameDay`'s `Calendar.getInstance()` (`PlayerRepository.kt:663`) and `System.currentTimeMillis()` (`:1305`) disappear. Because
  `Calendar` uses the device time zone at the moment of the call, a time-zone change today can reset a soft cap early; the frozen
  `window_end` removes that (a Deviation).

### Text

- Currency display names: `currency.<key>` (`TextRef`), plus short form for compact balances. Offer names and descriptions:
  `shop.<shop>.<offer>.name` / `.desc` (the Elder Isle literals at `ElderIsleShopScreen.kt:60-100` become text keys; the Slayer
  shop already uses string resources, `SlayerScreen.kt:81-87`, and keeps their ids as the Android-side resolution until the text
  step).
- `NotEnough`, `QuoteChanged`, `LimitReached` carry data only. The "not enough points" string
  (`R.string.slayer_not_enough_points`) and `elder_isle_shop_insufficient` stay in Android resources.

### Persistence

- New save fields: `wallet: BTreeMap<CurrencyId, u64>` (replaces `coins: u64` and `slayer.points`), `limits` (counters, with frozen
  `window_end`). `inventory` loses `carnival_ticket` and `elder_essence`.
- A snapshot version bump is required (`docs/sdk/persistence.md`). Migration from earlier SDK snapshots (if any exist by then):
  move the two inventory entries and `coins` / `slayer.points` into `wallet`. Android import: below.

### Deviations

1. **Tickets and essence leave the inventory** (D29). Android shows them in the inventory map and the loot list; the SDK shows them in
   the wallet view. They already cannot be sold (`GameDataRepository.kt:395-399`).
2. **`u64` saturating earn instead of wrapping `Long`.** Android's clamp `coerceAtMost(Long.MAX_VALUE)` is a no-op (`PlayerRepository.kt:581`,
   `:568`): at `Long.MAX_VALUE` the balance wraps negative. Unreachable in play (9.2e18 coins). Slayer points were `Int` (overflow
   at 2.1e9, also unreachable). Imports of a negative `coins` value (corrupt save) are clamped to 0 with a warning.
3. **A quote replaces caller prices.** `buyItem(itemKey, qty, priceEach)` and `sellItem(.., priceEach)` accept any price; the SDK
   charges the engine's price and fails with `QuoteChanged` when the client's expected amount differs. Reason: price rules in
   one place; a stale UI cannot overcharge or undercharge (D38).
4. **Rounding moves into `KindSpec`** (D39). Values are unchanged (truncate for prices, half-up for blessing cost), but the
   arithmetic is `f64` where Android uses `Float` for the Mercantile factor. To keep parity, `buy_unit_price` and `sell_unit_price`
   do the `Int * Float` step in `f32` exactly as `ShopViewModel.kt:331,339,344,348` (the parity sweep below enforces it); the rest
   of the stack is `f64` as everywhere else in `if-core`.
5. **`sell_value` is content, not a heuristic** (D40). The shipped table is the heuristic's output for the shipped content. Content
   changes no longer move prices implicitly (for example a new `crop` changes `sellPriceFor` through `seedCost / 4` today; in the
   SDK its `sell_value` must be authored). The generator must reproduce `max(basePrice, marketPrice / 3)` (`:330`) as the baked
   base, so the quote only applies the runtime multipliers and the clamp.
6. **Limit windows by `Clock` and the frozen `window_end`** instead of a `yyyymmdd` stamp from the device time zone (D42). Players who
   cross time zones no longer get an extra full-coin kill. The weekly XP-boost window keeps Android's "next reset after the last
   purchase" meaning (`PlayerRepository.kt:1308`).
7. **One cost model for all sinks** (D32): `NotEnough` carries the failing part, so a mixed cost (coins plus materials for building
   tiers and house tiles) reports exactly which part is short and is charged in one atomic step. Android spends the coin part and
   the material part in separate calls (`TownRepository.kt:232`, `HouseRepository.kt:690`; the material side was not read:
   `unverified`).
8. **`ironman_allowed` is per shop/offer** (D36). Android blocks the seasonal tier XP boost for ironmen (`SeasonalEventRepository.kt:351`)
   by checking the flag at the grant site; in the SDK that source carries `Origin::Purchased` / the flag, and the same rule applies
   everywhere. Android currencies have no ironman rule, and neither do the SDK's (no per-currency flags, D28).
9. **Slayer shop gets validated prices**: the cost is looked up from content, not passed by `SlayerViewModel` (`:296,324`). A
   cheater (or a stale UI) can no longer buy a 400-point helmet for 1 point by passing `cost = 1`.
10. **"Already owned" check** (`SlayerViewModel.kt:327-330`) is not expressible as a `Limit` (a lifetime limit would also block
    re-buying after the item is lost or sold). It becomes the `max_owned` requirement of the offer (Decided 1); same player-visible
    behaviour.
11. **No debt (D47).** Not a deviation from Android (Android also refuses, `PlayerRepository.kt:623-629`), but a recorded limit: balances
    are unsigned and spends never overdraw; a debt mechanic is future work (below).
12. **`marketplace.json` `stock` stays unenforced** (Decided 2), as in Android; no player-visible change.

### Alternatives

- **Keep coins as `u64` field and model only the other three as wallet entries.** Smaller change, but two storage paths for "pay with
  currency" and two error types; rejected by D27/D29.
- **Per-currency ironman or realm flags** (for example "ironman cannot earn essence"). Rejected (D36): rules about who may earn or
  buy belong to the sources.
- **A `Cost` with `Any`/`All` trees** instead of alternatives. More general, but UI and quoting need a closed list; two levels
  (alternatives of conjunctions) cover every known case.
- **Quote revision counter** instead of comparing expected costs: smaller commands, but every state change that could alter a quote
  (level-up, equip, daily reset) would bump it; a value comparison fails only when the price actually changed.
- **Price quote as `f64` for the Mercantile factor** (drop the `f32` step). Simpler, but different at truncation edges (`7 * 0.75f`
  type cases); not taken, see Deviation 4.
- **Per-currency rounding in `currencies.json`.** Not needed: rounding depends on the *kind* of modifier, not on the currency.

### Replaces (adoption)

- **Adoption step.** Mixed, by sub-unit (`docs/sdk/bindings.md` "Android adoption path"):
  - **Step 1 (pure functions), possible earlier than the engine:** `buy_unit_price`, `sell_unit_price`, the boss soft-cap multiplier
    helper (`Scale` application) and `discountedBoneCost`'s half-up rounding. Needs: `economy::quote` helpers and the `KindSpec`
    rounding mode. They take multipliers as arguments, so Kotlin keeps computing the multipliers until step 3.
  - **Step 2 (content):** `currencies.json`, `shops.json` (`slayer`, `elder_isle`), `sell_value` on items, the legacy folding of
    price/reward fields. `GameDataRepository` then reads `Cost`/`Grant` and the two Compose catalogues render from content.
    Needs: `if-content` types and validator V26-V35.
  - **Step 3 (collect/settlement):** loot currency keys settle into the wallet; `Player.coins`, `slayerPoints` and the two inventory
    entries are mapped to a wallet snapshot per operation (dual state: Room remains the store). Needs: `Wallet`, `Command::Collect`,
    limits and the `Scale` rule (D44/D45), the Sigil `loot_scalable` hook.
  - **Step 4 (whole engine):** `Command::Buy`, `Sell`, `Quote` views, `NotEnough`; `Player.coins` and `PlayerFlags.slayerPoints` leave
    Room. Needs: Phase 5 engine, `ViewQuery` for list views.
- **Removed from Android** (becomes SDK calls or is deleted):
  - `PlayerRepository.kt:576-583` (`addCoins`, `addCoinsUnlocked`) and `:621-629` (`spendCoins`, `spendCoinsUnlocked`): thin wrappers over
    the wallet, then removed at step 4.
  - `PlayerRepository.kt:1092-1107` (`buyItem`) and `:1116-1180` (`sellItem`, `sellItemsBulk`): replaced by `Command::Buy`/`Sell`.
  - `PlayerRepository.kt:979-998` race change cost branch, `:1297-1326` XP boost purchase, `:636-660` boss soft cap and
    `bossFullCoinKillsLeft`, `:662-666` `gameDay` (still used elsewhere until those units move), constants `:1738,1745-1746,1752-1754`.
  - `ui/viewmodel/ShopViewModel.kt:238-362` (`sellPriceFor`, `discountedPrice`, `mercantileBuyDiscount`, `mercantileSellBonus`,
    `mercantileCapeBonusFromState`) and the maps `:708-...`: replaced by `Quote` views; the generator reads them once and they are deleted.
  - `repository/ChurchRepository.kt:65-67` (`discountedBoneCost`) becomes a wrapper over the Blessing cost helper.
  - `repository/SlayerRepository.kt:99,203-209,246-254,267-313`: points arithmetic and shop spend go to the engine; task logic stays
    until the slayer proposal moves it.
  - `repository/CarnivalRepository.kt:20-58` (`ticketBalance`, `redeemForItem`, `redeemForXp`, `awardTickets`) at the carnival step.
  - `ui/screen/SlayerScreen.kt:80-88` and `ui/screen/ElderIsleShopScreen.kt:58-...` (catalogues), `ui/viewmodel/ElderIsleShopViewModel.kt:54-64`
    (`buyBundle`), and the `"carnival_ticket"` / `"elder_essence"` strings in `GameDataRepository.kt:397` and `HomeScreen.kt:694,1086,1206`.
  - `repository/SeasonalEventRepository.kt:320-327,420-421` (token day cap, constants) at the seasonal step.
  - JSON assets that move to SDK content: `assets/data/carnival_prizes.json` (carnival step), `assets/data/marketplace.json` (marketplace
    step), price/cost/reward fields of the files named in the folding table.
- **Stays in Android:** Compose screens (`SlayerScreen`, `ElderIsleShopScreen`, `ShopScreen`, `CarnivalScreen`, HomeScreen chips), the
  ViewModels' `UiState` and snackbars, string resources (`R.string.slayer_not_enough_points`, `elder_isle_shop_*`), format helpers
  (`formatCoinsBrief`), the skill picker for lamps, Room until step 4, `playerMutex` until step 4 (the engine then owns atomicity).
  They are driven by the quote and wallet views and the `NotEnough`/`QuoteChanged` errors instead of local arithmetic.
- **Kotlin-facing surface** (UniFFI as generated, sketch):

```kotlin
// package uniffi.if_ffi
data class CurrencyId(val key: String)
data class WalletView(val balances: List<CurrencyBalance>)
data class CurrencyBalance(val id: CurrencyId, val amount: ULong, val visible: Boolean)

sealed class CostPartView {
    data class Currency(val id: CurrencyId, val amount: ULong) : CostPartView()
    data class Item(val key: String, val qty: UInt) : CostPartView()
}
data class CostView(val parts: List<CostPartView>)
data class LimitStatus(val used: UInt, val count: UInt, val resetsAt: Long?)   // epoch ms
data class QuoteView(val offer: String, val alternative: UByte, val cost: CostView,
                     val grants: List<GrantView>, val limit: LimitStatus?)
data class OfferView(val id: String, val nameKey: String, val quotes: List<QuoteView>,  // one per alternative
                     val locked: LockReason?, val limit: LimitStatus?)
data class ShopView(val id: String, val offers: List<OfferView>)

sealed class CommandError : Exception() {
    data class NotEnough(val part: NotEnoughPart, val need: ULong, val have: ULong) : CommandError()
    data class QuoteChanged(val current: QuoteView) : CommandError()
    data class LimitReached(val status: LimitStatus) : CommandError()
    // ...
}

interface Engine {
    fun wallet(): WalletView
    fun shop(shop: String, query: ViewQuery): ShopView
    fun sellQuote(items: List<ItemQty>): SellQuoteView
    fun execute(cmd: Command): Outcome            // Command.Buy / Command.Sell as in engine-api
}

// step 1: pure helpers, available before the engine
fun economyBuyUnitPrice(list: ULong, buyMult: Double): ULong
fun economySellUnitPrice(base: UInt, sellMult: Double, buyCap: ULong?): ULong
fun economyBossCoinScale(used: UInt, count: UInt, scale: Double, base: ULong): ULong
```

- **Call-site changes** (by caller found when tracing up):
  - `ShopViewModel` (`:238-362`, buy path `:527-623`): reads `ShopView`/`SellQuote`, sends `Command.Buy`/`Sell` with `expected`; no price math. The
    XP boost row (`XP_BOOST_KEY`, `:183-186,622-623`) is a normal offer with a weekly `LimitStatus`; `XpBoostPurchaseResult.WEEKLY_LIMIT_REACHED`
    maps to `CommandError.LimitReached`, `NOT_ENOUGH_COINS` to `NotEnough`, `ALREADY_ACTIVE` stays a requirement error.
  - `SlayerViewModel.kt:296-331` and `SlayerScreen.kt`: render `ShopView("slayer")`, `buyEquipment` becomes `Command.Buy`; the "not enough
    points" pre-check (`:297`) is the offer's `affordable` flag from the view.
  - `ElderIsleShopViewModel.kt`, `ElderIsleShopScreen.kt`: render `ShopView("elder_isle")`; `essence` comes from `wallet()`.
  - `CarnivalViewModel.kt:200,292-573`, `CarnivalScreen.kt:154,1082`: balance from `wallet()`, `awardTickets` disappears (minigame results are
    grants through the engine), prizes through `ShopView("carnival")` at the carnival step.
  - `HomeViewModel.kt:1003,1056,1105,1212,1287,1403,1720,1770,1814` coin extraction and `rollBossCoinSoftCap`: replaced by
    `Command.Collect`; the `bossCoinsReduced` note (`:715,943`) comes from `QuotedGrant.scaled` in the collect summary.
  - `QuestsViewModel`, `GuildDetailViewModel`, `StoryRepository`, `TowerViewModel`, `MonumentRepository` (`:47` tickets boon, `:77,94`
    spends), `TownRepository.kt:232`, `HouseRepository.kt:690`, `MercenaryRepository.kt:62`, `InnViewModel.kt:104`, `MercantileViewModel.kt:148-215`,
    `CombatViewModel.kt:1149`, `SkillsViewModel.kt:1076,1107`, `SeasonalEventRepository.kt:295,344,373`: each calls an engine command that
    spends/earns inside the engine; refunds (`addCoins(coinRefund)`) become the engine's own abort path.
  - `PlayerRepository.kt:979-998` race change: `Command::ChangeRace { race, alternative }` selects the alternative cost.
  - Reads of `inventory["carnival_ticket"]` / `["elder_essence"]` (`HomeScreen.kt:694,1086,1206`, `CarnivalViewModel.kt:200`) move to the wallet view.
- **Behaviour change for players:**
  - Carnival tickets and Elder essence no longer appear among inventory items (they show with the currency chips). Their quantities are unchanged.
  - Shop prices, sell prices, blessing costs and boss soft-cap payouts are unchanged for the shipped content (parity sweeps below).
  - A player who changes time zone mid-day no longer sees the full-coin boss counter reset or extend early; the day boundary follows the
    daily reset hour and the frozen window.
  - Slayer shop and Elder Isle shop items cannot be bought at a manipulated price (not reachable through the UI today).
  - An offer shows how many purchases or full-coin kills are left and when they reset (D43); Android shows full-coin kills left only
    for bosses (`BossInfoSheet.kt:84`).
  - Carnival ticket awards stay unscaled (`awardTickets`); only tickets that come in as loot of a Collect settlement scale with the sigil
    loot multiplier (`loot_scalable`), as today.
  - No other change; `none` for balances.
- **Data migration:**
  - Room needs no change until step 4. At step 3 the wallet snapshot is built per operation from `Player.coins`, `PlayerFlags.slayerPoints`
    and the two inventory entries, and written back after the engine call; the Room schema and the `PlayerFlags` JSON stay.
  - At step 4, `import_android_export` maps (D29): `players.coins` (clamped `>= 0`) to `wallet["coins"]`; `flags.slayer_points` to
    `wallet["slayer_points"]`; `inventory["carnival_ticket"]` and `inventory["elder_essence"]` to the wallet and removes them from the
    inventory (missing key = 0). `flags.guild_reputation` is dropped (unused). Limit counters import from `boss_coin_day`,
    `boss_coin_kills_by_boss`, `seasonal_boss_token_day`, `seasonal_boss_tokens_today`, `xp_boost_last_purchase_at`, `seasonal_market_purchases`:
    the `yyyymmdd` stamp is converted to a `window_end` using the player's `dailyResetHour` and the current `Clock`; a stamp that is not
    "today" yields a counter of 0 (the current Android behaviour, `PlayerRepository.kt:639`). `xp_boost_last_purchase_at` converts to the
    next weekly reset after that time (the Android rule, `:1308`). Field names are the `@SerialName` values of `PlayerFlags`; the exact
    spelling of the boss-coin and seasonal-token fields was not read: `unverified`.
  - Saves from earlier SDK snapshots: version bump, move the keys (see Persistence).

## Engine integration

See Proposal (commands, errors, views, state). The wallet participates in `Command::Collect` (step 3) and every shop/sink command (step 4).

## Parity tests

Android has almost no direct tests on these rules, so the SDK defines the checks (and the Kotlin side gains matching cases that run
against both implementations).

- **Existing Android tests that must pass unchanged against the SDK-backed wrapper:** `PlayerMutexCoverageTest.kt:102`
  (`activateXpBoost` still callable), `SaveRoundTripTest`, `SaveSlotIntegrationTest`, `SaveSlotSwitchTest` (coins survive a round trip; after
  step 4 they run against `snapshot()`/`import_android_export`), `HouseBillTest`, `TownRepositoryDiscountTest`, `MercantileSimulatorTest`.
  What they assert about coins was not read in full: `unverified`.
- **Price sweep (new, runs on both):** for each shipped marketplace entry and Mercantile levels `1..=99`, cape bonus in
  `{0.0, 0.05, 0.10}`, prestige sell multiplier in `{1.0, 1.10, 1.25}`: `buy_unit_price` equals `discountedPrice` and `sell_unit_price`
  equals `sellPriceFor` (Kotlin driven through a test harness over the shipped catalogue). Includes the float edges `7 * 0.75f = 5`,
  the floor `0.50f`, and the buy clamp `min(result, buyPrice - 1).coerceAtLeast(1)`.
- **Sell table parity (D40):** generated `sell_value` for every item key of the shipped content equals the `basePrice` stage of
  `sellPriceFor` (with `max(basePrice, max(1, marketPrice / 3))`) evaluated in Kotlin; one failing key fails the test.
- **Property test (D41):** for random levels, cape bonuses and multipliers, `sell_unit_price(item) <= buy_unit_price(item) - 1` whenever
  both exist, and `sell_unit_price >= 1`. The product `sell * buy` loop `buy-then-sell` never yields coins.
- **Blessing cost:** `discountedBoneCost(blessing, costMult)` for every shipped blessing and `costMult` in `{1.0, 0.95, ..., 0.5}` equals
  `Rounding::HalfUp` on `boneCostFor * costMult` with minimum 1 (`ChurchRepository.kt:65-67`).
- **Boss soft cap (D42-D45):** sequence of 5 won kills of one boss in one game day pays `base, base, base, trunc(base*0.25), trunc(base*0.25)`;
  a lost kill does not consume a slot; the next day (after the reset hour) pays `base` again; two bosses count separately; the day
  boundary moves with `dailyResetHour` (6 and 4) and a time-zone change inside the window does not shift it. Then blessing and
  sigil multipliers apply on the truncated value (`(trunc(base*0.25)) * coinBlessingMult * coinMult` truncated, `PlayerRepository.kt:1262`).
- **Seasonal tokens:** the 26th boss token of a day is not awarded; award capped at `tokenGoal` (`SeasonalEventRepository.kt:426`); tokens
  are not a wallet entry (no `CurrencyId`).
- **XP boost:** one purchase per weekly window; the second fails with `LimitReached` until the reset (Monday at the reset hour); the
  window is derived from the last purchase time (`PlayerRepository.kt:1308`).
- **Spend atomicity:** a `Cost` of `[coins 100, Item bone x5]` with only coins available changes nothing and reports
  `NotEnough { part: Item(bone) }`; with `[Currency coins 100, Currency slayer_points 50]` and 49 points, coins stay untouched.
- **Wallet saturation:** `earn(coins, u64::MAX)` then `earn(coins, 1)` stays at `u64::MAX`; a currency with `cap = 1000` clamps.
- **Quote staleness:** `Command::Buy` with an `expected` computed before a Mercantile level-up fails with `QuoteChanged { current }`, and the
  retry with `current.cost` succeeds.
- **Folding:** every shipped price/reward field in the table produces the same amount through `Cost`/`Grant` as the legacy field (a golden
  dump of all costs and grants of the shipped content before and after the legacy reader).
- **Import:** a `PlayerRow` with `coins = 1234`, `slayerPoints = 56`, `inventory = {carnival_ticket: 7, elder_essence: 8, bones: 3}` imports to
  `wallet = {coins: 1234, slayer_points: 56, carnival_ticket: 7, elder_essence: 8}` and `inventory = {bones: 3}`; a negative `coins`
  imports as 0 with a warning.
- **Validator:** one positive (shipped content has no V26-V35 error) and one negative fixture per rule.

## Open questions

## Decided (2026-12-07)

Accepted by the authors; they replace the earlier open questions of the same names.

1. **Offer effects and "already owned".** `OfferData.effect: Option<OfferEffect>`, a closed enum for non-item grants: `XpLamp { amount }`
   (slayer lamps, `SlayerViewModel.kt:296-322`; carnival `xp_lamp`, `CarnivalRepository.kt:29-31,41-52`), `GrantPet`, `SkipSlayerTask`,
   `SkipBountyCooldowns`, `SkipMinigameCooldown`, further members as the Night Market (`seasonal.rs:137-151`) and carnival steps need
   them. `OfferData.max_owned: Option<u32>` covers "already owned" refusals (slayer equipment, `SlayerViewModel.kt:327`); it is a
   requirement, not a `Limit`.
2. **`marketplace.json` `stock`:** ignored for now, as Android does. It folds into `Lifetime Block` only after the number of `Limited`
   entries in the shipped data has been checked. **To-do:** count `Limited` entries (not checked: `unverified`).
3. **Non-shop sinks** (monument, town, house, mercenary, bounty reroll) carry their own `Cost` fields on their content rows and pay
   through the same `Wallet::spend`. No `ShopId` for them.
4. **`buy_discount: bool` per offer** decides whether the Mercantile discount applies. Android applies it to marketplace prices only
   (`ShopViewModel.kt:338-339`).
5. **Isle currencies stay hidden from the mainland wallet view** (Android's HomeScreen shows essence only in the isle block,
   `HomeScreen.kt:694`), and V31 forbids charging them in a mainland shop.
6. **`loot_scalable`:** `carnival_ticket = true`, `elder_essence = true`, `coins = false`, `slayer_points = false`. Scaling applies only to
   loot rolled by a Collect settlement, never to Grants or awards (see `core/sockets-and-sigils.md`, updated in parallel).
7. **No debt mechanic at this stage** (D47, Out of scope). Every spend is checked and atomic and fails with
   `NotEnough { part, need, have }`; balances never go negative.
8. **Prices and views** (D38-D45 restated and confirmed): the engine computes a `Quote` (final costs and grants after modifiers, rounding,
   floors, clamps); `Buy`/`Sell` carry the expected quote and fail with `QuoteChanged` when it differs; sell price `<=` buy price `- 1` is
   an invariant covered by a property test; rounding mode and minimum live in `KindSpec` (buy/sell truncate, min 1; blessing cost round
   half up, min 1); `sell_value` is a content field generated once from Android's key-pattern heuristic and required for sellable items;
   `Limit { window, count, on_exceed }` with `LimitStatus { used, count, resets_at }` in views; a `Scale` limit applies to the base grant
   first (truncated), then modifiers; counters increment at settlement; windows use the player's daily reset hour. A generic list query
   `ViewQuery { sort: Vec<(SortKey, Direction)>, filter: Vec<Filter> }` is a recorded requirement (each list declares its supported keys;
   the choice is client state, never saved; unrelated to the canonical RNG draw order), built in Phase 5.
9. **Order of work:** content reference tooling, then variables/curves/modifier activation, then sockets and sigils, then currencies and
   shops. Nothing here is built in the Phase 2 branch.

### Future work

- Debt mechanic (negative balances, credit): far future, designed separately; to be added only inside `Wallet::spend`. Until then no
  negative amounts, overdraft fields or signed types.
- Fold `marketplace.json` `stock` into `Lifetime Block` after the `Limited` count is checked.
- Marketplace, carnival prizes and Night Market shop steps; the full `OfferEffect` member list.
- `ViewQuery` implementation (Phase 5).

## Open questions

- **Notice for limit refusals.** Whether `Notice::LimitReached` is wanted in addition to `CommandError::LimitReached` is not decided.
- **Documents outside `proposals/` that should change:** `docs/sdk/state-model.md` (`coins: u64` and `slayer.points` become `wallet`;
  invariant "items and coins never go negative" becomes "wallet and inventory never underflow"); `docs/sdk/engine-api.md`
  (`NotEnoughCoins` becomes `NotEnough`, `Buy`/`Sell` shapes, `ViewQuery`); `docs/sdk/sessions-and-time.md` (limit windows use `ResetClock`);
  `docs/sdk/crate-layout.md` (Android to Rust table: `PlayerRepository` coin functions, `CarnivalRepository`, `SlayerRepository` shop part);
  `docs/proposals/core/content-types.md` (rule table V26-V35, `currencies.json`, `shops.json`); `crates/if-content/src/schema/registry.rs:43-49`
  (`UNLISTED_ITEMS` loses `coins`, `carnival_ticket`); `docs/proposals/core/modifiers.md` (`KindSpec` rounding, `Origin::Purchased` on
  offers); `docs/proposals/core/sockets-and-sigils.md` (`loot_scalable`, being updated in parallel); `docs/proposals/prestige/prestige-points.md` (stays derived).
- **Facts not verified:** Elder Isle shop entries after line 100 of `ElderIsleShopScreen.kt`; what each save-slot and house/town test asserts
  about coins; the exact `@SerialName` of the boss-coin and seasonal-token flags; whether every carnival ticket source bypasses
  `scaleLootWithSigils`; the number of `Limited` marketplace stocks. The caller's line hints for `ShopViewModel.kt:300-348` were checked
  against the file: the sell heuristic is `:238-336`, the buy discount `:338-345`, the sell bonus `:347-348`.

## Decision log

- `2026-12-07` — open: proposal written against Android `acb5e303`. Decisions D27-D34, D36-D45 (listed under "Decided design") were
  accepted by the authors before writing and are recorded as the design, not as questions; the open questions above cover only what those
  decisions leave unspecified.
- `2026-12-07` — open: second round of author decisions applied (all accepted): `OfferEffect` and `max_owned`; `stock` ignored for now
  (count of `Limited` entries is a to-do); non-shop sinks carry own `Cost`; `buy_discount` per offer; isle currencies hidden on the
  mainland; `loot_scalable` fixed (ticket and essence true, coins and slayer points false, Collect loot only); explicit no-debt statement
  (D47, Out of scope, Future work); Quote/Limit/ViewQuery restated; order of work recorded. Validator ids V26-V35 kept (V24/V25 are the
  implemented light-armour rules, V36-V41 belong to sockets-and-sigils; no collision). Resolved open questions moved to "Decided
  (2026-12-07)"; the decision stays `open`.
- `2026-12-07` — naming rule applied: currencies, shops and offers carry a required author-facing `doc` (V55, defined in
  `core/content-reference.md`); `display_name` stays the player-facing text key.
- `2026-12-08` — revised by the pre-Phase 3 grilling (decision stays `open`): D36 now reads "ironman and realm rules are written as
  `requires` (with an `InSphere` leaf) on the source or as policy rules of the Ironman and realm spheres"; `ironman_allowed` and `Realm`
  fields give way to that (`Realm` becomes the realm sphere group). `Grant` gains `Effect { effect, op: Apply | Extend | Refresh | Upgrade }`,
  so any granting source can apply, extend or upgrade effects. A new currency `time_essence` (offline time turned into warp time) is
  planned; the bare word "essence" is not used, Elder essence is `elder_essence`. Designs to come in `core/spheres-and-effects` and
  `core/game-clock`.
