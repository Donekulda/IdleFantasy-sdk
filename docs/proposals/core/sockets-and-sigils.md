# Proposal: Sockets and sigils (Sigil Stones embedded in Elder pieces)

- **Decision:** open
- **Fidelity:** adapted (the numbers of every stone, the +5% per stone linear stacking, game-wide application and the Isle behaviour
  are kept; storage, content shape, the host-active rule, ownership rules and the refund on host loss are redesigned; every
  difference is listed under Deviations)
- **Reference:** IdleFantasy-android @ `acb5e303`

## Origin

- **Source:**
  - State: `PlayerFlags.embeddedSigils: Map<String, String>` (piece key to stone key; absent piece = empty socket; "one stone per
    piece for now"), `app/src/main/kotlin/com/fantasyidler/data/model/PlayerModels.kt:338-340`, serial name `embedded_sigils`.
  - Bonus aggregation: `private data class SigilBonuses` and `sigilBonusesFrom(flags)`,
    `app/src/main/kotlin/com/fantasyidler/repository/PlayerRepository.kt:315-340`.
  - Loot scaling: `scaleLootWithSigils`, `PlayerRepository.kt:342-359` (the rounding is `sigilScaledQty`, `:83-93`, its own proposal
    `economy/sigil-scaled-qty.md`).
  - Isle XP: `isleXpMult`, `PlayerRepository.kt:57-63`; `isleFramesXp`, `:65-81`.
  - Embed and remove: `ElderArmorMasterViewModel.embedSigil` / `removeSigil`,
    `app/src/main/kotlin/com/fantasyidler/ui/viewmodel/ElderArmorMasterViewModel.kt:162-199`; the stone table `sigilStones`
    (`:95-104`), `SigilStone` / `SigilStoneRow` (`:39-54`), the 8 piece recipes (`:63-80`).
  - Tests: `app/src/test/kotlin/com/fantasyidler/repository/SigilScaledQtyTest.kt`, `repository/IsleXpDisplayTest.kt:95-114`,
    `repository/SapphireFlatPreviewTest.kt:81`, `ui/viewmodel/DisplayParityTest.kt:16-45`, `ui/viewmodel/SapphireXpMainlandTest.kt:28-79`.
    No test covers `sigilBonusesFrom`, `scaleLootWithSigils`, `embedSigil` or `removeSigil` (searched `app/src/test` for `igil`).
- **Kind:** data model (`embeddedSigils`) + repository logic (bonus aggregation and loot scaling) + ViewModel logic (embed/remove).
  There is no JSON content: the six stones and their effects are Kotlin literals.
- **Purpose:** the player crafts Elder armour pieces (Elder Isle endgame), then embeds one Sigil Stone (a coloured Elder gem item)
  into the single socket of each piece. Every embedded stone gives +5% of one thing, stacking linearly with other stones of the same
  colour, on the mainland and on the Isle.
- **Behaviour:**
  1. **The six stones** (`ElderArmorMasterViewModel.kt:96-103`; the effect text is display-only, the code is in `sigilBonusesFrom`):

     | Stone item key | Display name | Effect today | Code |
     |---|---|---|---|
     | `elder_sapphire` | Sapphire Sigil Stone | +5% XP | `xpMult` (`PlayerRepository.kt:333`) |
     | `elder_ruby` | Ruby Sigil Stone | +5% coins | `coinMult` (`:334`) |
     | `elder_emerald` | Emerald Sigil Stone | +5% quantity of all other loot | `lootMult` (`:335`) |
     | `elder_amethyst` | Amethyst Sigil Stone | +5% `elder_essence` | `essenceMult` (`:336`) |
     | `elder_topaz` | Topaz Sigil Stone | +5% `ancient_sigil` | `sigilMult` (`:337`) |
     | `elder_diamond` | Diamond Sigil Stone | +5% `elder_bone` | `boneMult` (`:338`) |

  2. **Aggregation.** `stones = flags.embeddedSigils.values`; each multiplier is `1.0 + stones.count { it == key } * 0.05` (`Double`).
     Counts range 0..8 (8 pieces, one socket each), so the largest multiplier is `1.40`. Stacking is linear in the count, not
     compound. The mixed example in `SapphireXpMainlandTest.kt:46` is `1.15`.
  3. **XP.** The sapphire multiplier is a plain extra factor after the boosts. Mainland session collect:
     `(scaledXp * boostRepo.xpMultiplier(skillName, flags, prayerCapeMult) * sigils.xpMult).toLong()` (`PlayerRepository.kt:270`); multi
     skill collect `(withPet * boostRepo.xpMultiplier(skill, flags, capeMult) * sigils.xpMult).toLong()` (`:1235`); flat grants
     (`previewFlatXpGrant`, `:1293`). The multiplier is applied even when the player is an ironman (the boost chain is
     ironman-inert, the sigil factor is not: `:270,:1235`).
     Isle: `(xp * isleXpMult(level, embeddedSigils)).toLong()` with
     `isleXpMult = elderLevelXpMult(level) * (1.0 + sapphires * 0.05)` (`:62-63`, applied at `:382`, `:422`); the Isle is walled off
     from the mainland boost chain ("isle is walled off from mainland bonuses", `:361-365`) but keeps the sapphire factor.
  4. **Coins.** Mainland: `player.coins + (coinsGained * coinBlessingMult * sigils.coinMult).toLong()` (`:1262`); Isle:
     `(coinsGained * bonuses.coinMult).toLong()` (`:389`). Coins that arrive as a `"coins"` entry of a generic skill session item map
     are taken out of the map and paid through `addCoins(coinsFromItems * boostRepo.coinMultiplier(...))`
     (`app/src/main/kotlin/com/fantasyidler/ui/viewmodel/HomeViewModel.kt:1403-1408`) **without** the ruby factor; the other collect
     paths read (`applyMultiSkillResults` callers `:1146,:1295`, `applyElderMultiSkillResults` `:1060,:1216`) do get it. Whether the
     skipped path is intended is not stated in code: `unverified`.
  5. **Loot.** `scaleLootWithSigils` (`:347-359`): skips everything when all four loot multipliers are `1.0`; else per entry picks
     `m` by **item key**, regardless of whether the matching stone is embedded: `elder_essence` gets `essenceMult`, `ancient_sigil`
     gets `sigilMult`, `elder_bone` gets `boneMult`, every other key gets `lootMult`; then `if (m == 1.0) qty else sigilScaledQty(qty, m)`.
     Consequence: with eight emerald stones and no topaz stone, `ancient_sigil` is **not** scaled (it takes `sigilMult = 1.0`, not
     `lootMult`). Coins never reach this function on the paths read (they are removed first, `HomeViewModel.kt:1003,1056,1105`).
  6. **Game-wide.** "Sigil stones apply game-wide, so mainland collects pick up the same xp/loot mults an isle collect would"
     (`PlayerRepository.kt:263-265`, `:1213-1215`). The bonuses are read from the flags at every collect and aggregate over **all**
     entries of the map; nothing checks that the host piece is owned, equipped or even exists any more.
  7. **Embed** (`ElderArmorMasterViewModel.kt:166-189`): returns silently when `pieceKey` is not one of the 8 recipes (`:168`) or
     `stoneKey` is not one of the 6 stones (`:169`); reads the flags (`:170`); consumes one stone with `consumeItems` and shows
     `elder_armor_missing_stone` when the player has none (`:171-175`); refunds the previously embedded stone (`:177-180`); writes
     `embeddedSigils[pieceKey] = stoneKey` through `updateFlags` (`:181-182`). The flags are read **before** the consume and written
     after it, as separate repository calls, so the sequence is not atomic. The check on the piece is only "a recipe with this key
     exists"; ownership is not checked. The screen only offers the picker for rows in `craftedRows` (`ElderArmorMasterScreen.kt:132-159`,
     "Craft your first Elder piece via Smithing to unlock the Sigil Embedder", `:143`), and a stone row is clickable only when
     `row.owned > 0` (`:180,187`).
  8. **Remove** (`:191-199`): if a stone is embedded, add it back to the inventory and delete the map entry. Nothing is destroyed.
  9. **The 8 pieces** (`ElderArmorMasterViewModel.kt:64-79`): `elder_helm` (Head), `elder_platebody` (Body), `elder_platelegs` (Legs),
     `elder_boots` (Boots), `elder_cape` (Cape), `elder_shield` (Shield), `elder_signet_ring` (Ring), `elder_amulet` (Necklace). Each is
     crafted from Starforged Bars, Starwood or Abyssal Logs, one Elder gem for ring and amulet, and 5 Ancient Sigils. Each has exactly
     one socket (the map holds one stone per piece key). Crafting does not mention sockets; the socket is implied by the map.
- **Inputs / data:** `PlayerFlags.embeddedSigils`; the inventory (`Player.inventory`, stone counts); the recipes and the stone table
  (Kotlin literals). The stone items themselves exist in `app/src/main/assets/data/items.json` (the gem list near `:280-285`:
  `elder_sapphire`, `elder_ruby`, `elder_emerald`, `elder_diamond`, `elder_topaz`, `elder_amethyst`) and are bought in the Elder Isle
  shop for 300 essence each (`ui/screen/ElderIsleShopScreen.kt:84-114`, cost from `currencies.md`).
- **State & side effects:** embed and remove write `PlayerFlags.embeddedSigils` and the inventory. The bonuses are derived at each
  collect and are never stored. No event, no notification.
- **Callers (up):**
  - Bonus consumers in `PlayerRepository.kt`: `applySessionResults` (`:265,:270,:274`), `applyElderMultiSkillResults`
    (`:376,:382,:388,:389`), `applyElderSessionResults` (`:421-423`), `applyMultiSkillResultsUnlocked` (`:1215,:1220,:1235,:1262`),
    `previewFlatXpGrant` (`:1293`).
  - Which game systems reach those four functions (so which rewards the sigil factors touch): sessions collected in
    `HomeViewModel.kt` (`:1010,:1060,:1146,:1216,:1295,:1358,:1392,:1419,:1737,:1773,:1797,:1826,:2095`), quest and guild rewards
    (`QuestsViewModel.kt:223`, `GuildDetailViewModel.kt:134,164`), farming (`FarmingRepository.kt:83,172`), tower
    (`TowerViewModel.kt:554`), house (`HouseRepository.kt:692`), slayer (`SlayerRepository.kt:307`), carnival XP redeem
    (`CarnivalRepository.kt:46`), inventory XP use (`InventoryViewModel.kt:721`). Which of them pass non-empty items or coins to
    the function was not read per call site: `unverified`.
  - Display and estimates (mirror the payout): `sigilXpMult` (`HomeViewModel.kt:2267-2268`, used `:540,:1379`; `displayStoredXp`
    `:2270-2276`), `isleFramesXp` (`HomeViewModel.kt:533,:1580`, `CombatViewModel.kt:1412`, `DungeonPreviewXp.kt:129`),
    `isleXpMult` (`CraftingViewModel.kt:264,:529`, `SkillsViewModel.kt:262,:1029`), `sigilXpMult` in `SkillsViewModel.kt:259,:263,:551,
    :614,:739,:855,:1029` (`batchQueueEstimate`, `:1670-1671`). Note these duplicate the rule: `sigilXpMult` counts sapphires a second
    time, separate from `sigilBonusesFrom`.
  - UI: `ElderArmorMasterViewModel` / `ElderArmorMasterScreen.kt:155-187` (embed, remove, names, effect text), `ElderIsleShopScreen.kt`
    (the stones as shop rewards).
- **Platform coupling:** Room (flags JSON + inventory JSON), `playerMutex` (the only atomicity of collect; the embed sequence is not
  under it), Android string resources for the snackbars (`elder_armor_*`). The stone display names and effect texts are English
  literals in a ViewModel.

## Proposal

- **Target:** `if-content` (new table `sigils.json`, new shared `Sockets` struct, an optional `sockets` field on `EquipmentData`,
  validator rules V36-V41) and `if-core` (`modifiers`: `ModifierSource::Sigil` at rank 45, the sigil term builder; `state`: the
  embedding state; `economy`: the loot-target resolution that feeds `economy::sigil::sigil_scaled_qty`). The engine commands, events
  and views belong to Phase 5.

### Decided design (2026-12-07)

All items below were accepted by the authors before this document was written; they are the proposal, not questions. Numbers
continue the series of `currencies.md` (D27-D45) and `light-armour.md`.

- **D13** `sigils.json` is its own content table keyed by **item key**. An item becomes embeddable only by having an entry; the
  validator checks that the item exists.
- **D14** One shared `Sockets { count, accepts }` struct is an optional field on any host model; a model without it cannot take
  sigils. Only `EquipmentData` gets it for now (the 8 Elder pieces, `count = 1` each). Skills and other hosts add the same field when
  they are designed.
- **D15** Sigil effects reuse the modifier vocabulary (kind, skill or stat, op, value) and enter the stack as `ModifierSource::Sigil`
  terms. Quantity effects add a target: an item, a currency, or "all loot".
- **D16** A sigil is active only while its host is active: equipped for equipment, always for a skill. **Deviation** from Android
  (stones apply even when the piece is not worn, not owned or no longer exists); the reason is bounded power (see Deviations).
- **D17** Embedding state is keyed by the **host key** (as in Android). There are no per-instance items.
- **D18** Not implemented in the Phase 2 branch. This is a design proposal for content (Phase 1 style), state (Phase 3) and commands
  (Phase 5). Order of work (final, 2026-12-07, F7): content reference tooling, then variables/curves/modifier activation, then
  sockets and sigils, then currencies and shops.
- **D19** `accepts` is a list of sigil tags; empty means any sigil. The Elder pieces use empty.
- **D20** The most specific target wins per item (an `elder_essence` drop gets the amethyst bonus only, not emerald as well). Stones
  with the same target stack linearly (`1 + n * 5%`). Each (kind, target) pair becomes **one** `Mul(1 + sum of percents)` term from
  `ModifierSource::Sigil`, so XP and coins compose as one extra factor on top of boost, blessing and prestige exactly like Android.
  The stack sums all `Add` terms before multiplying, so the builder must emit `Mul`, not many `Add` terms.
- **D21** Removing or replacing a sigil returns it to the inventory; nothing is destroyed.
- **D22** Sigil rank is 45 (after Prestige 40, before Gear 50), provisional like Pet's 35.
- **D23** The player must own the host to embed. **Deviation** from Android, which only checks that the piece recipe exists.
- **D24** When the last copy of a host leaves the inventory, its sigils return to the inventory and the engine emits a
  `SigilsReturned` event.
- **D25** A sigil entry has `on_elder_isle` (default `true` = applies everywhere). All six Elder stones keep the default, as in Android.
- **D35** A sigil effect can target an item, a currency, or "all loot". "All loot" = every item (except pets and heirlooms, F3) plus
  every currency whose `loot_scalable` flag (`currencies.md`) is `true`, and it applies only in settlements whose kind declares loot
  scaling (F2). Currencies: `coins` false (ruby uses the `Coins` modifier kind),
  `slayer_points` false, `carnival_ticket` true, `elder_essence` true (amethyst wins for essence by D20). The ticket consequences are
  resolved under "Carnival tickets and `loot_scalable`" below.

### Decided (2026-12-07)

Final decisions of the authors, all accepted; they replace the open questions they answered and override any earlier wording in this
document. Labelled F1-F7 so they do not collide with the D-series of the sibling proposals.

- **F1 Loot quantity vocabulary.** `ModifierKind::LootQuantity` and `ModifierScope::Loot` are added to the closed modifier vocabulary.
  To-do for `core/modifiers.md`: add the kind (percent kind, default op Add, stochastic rounding through `sigil_scaled_qty`, never below
  the input quantity), the scope `Loot(LootKey)`, and the source `ModifierSource::Sigil`. Rank 45 stays provisional (F7).
- **F2 What "all loot" scales: settlement kinds.** The emerald (and every other all-loot) multiplier applies to **session loot**
  (rolled by a `Collect` settlement) and **farming harvests** (crop yield). It does **not** apply to quest and guild reward items,
  house refunds, returned seeds, or XP-only redemptions (carnival tickets spent for XP, slayer points). Android scales all of these
  today (`QuestsViewModel.kt:223-227`, `GuildDetailViewModel.kt:134,164`, `HouseRepository.kt:692-696`,
  `FarmingRepository.kt:172-176` including the returned seed), so quest and guild rewards, house refunds and returned seeds are a
  documented **deviation** (Deviation 5). It is implemented as an engine **settlement kind**, not a per-item flag:

  ```rust
  // if-core: economy (sketch)
  pub enum SettlementKind { SessionLoot, Harvest, Reward, Refund }
  impl SettlementKind {
      /// Whether sigil `LootQuantity` scaling applies to the items this kind pays out.
      /// SessionLoot and Harvest: true. Reward and Refund: false.
      pub const fn scales_loot_with_sigils(self) -> bool { todo!() }
  }
  ```

  `loot_multiplier` is asked only when the kind says so; the returned seed of a harvest is a `Refund` part of the settlement and is not
  scaled even though the crop yield of the same harvest is. XP (sapphire) and coin (ruby) factors are not governed by the kind (F4).
- **F3 Stones count as loot; pets and heirlooms never do.** The six stone items are ordinary items for the all-loot target: the
  Elder gems drop from enemies (`elder_ruby`, `elder_sapphire`, `elder_diamond`; `app/src/main/assets/data/enemies.json:4063,4122,4181`)
  and Android scales them with emerald (parity). The Diamond stone scales `elder_bone`, not the `elder_diamond` item, so
  `elder_diamond` takes emerald. Pets and heirlooms are **never** scaled, and the exclusion is **derived from content** (membership in
  the pets table, the heirloom flag of the item), not a hard-coded key list. Android splits pets out before collect
  (`app/src/main/kotlin/com/fantasyidler/ui/viewmodel/HomeViewModel.kt:1110,1213,1288,1390,1409,1721`) and `grantItems` sets heirlooms
  to 1 (`app/src/main/kotlin/com/fantasyidler/repository/PlayerRepository.kt:248`). The exact content field that marks a heirloom is
  `unverified` here (the item schema was not re-read).
- **F4 Ruby applies to every settled coin source.** A deliberate deviation: Android's session-coin path
  (`HomeViewModel.kt:1403-1408`) skips ruby; the SDK does not (Deviation 6).
- **F5 Carnival tickets.** `carnival_ticket` keeps `loot_scalable = true`, but scaling applies only to loot rolled by a `Collect`
  settlement (kind `SessionLoot`), never to Grants or awards. Mini-game awards and the monument touch boon stay unscaled, as today.
- **F6 Client text.** The Android UI says "+5% loot chance" but the code scales **quantity**. The SDK client text says "+5% loot"
  (the `sigil.elder_emerald.desc` text; text itself lives in the localisation tables, not here).
- **F7 Interplay with modifier activation (`core/modifier-activation.md`, being written in parallel).** Sigil terms use
  `ModifierSource::Sigil` at rank 45 (provisional). A sigil is active while its host is active; for equipment the host stage is
  `equipped`. A sigil term is built with `Origin::Earned` and carries its `on_elder_isle` field (default `true`). Sigil terms carry an
  **origin pointer** `(table, key)` (here `("sigils", stone key)`) and an optional `desc_key` in the aggregated modifier registry.
  The exact registry field names belong to `modifier-activation.md` and are `unverified` here. **Sockets are not built in the Phase 2
  branch.** Order of work: content reference tooling, then variables/curves/modifier activation, then sockets and sigils, then
  currencies and shops.

### Shape

```rust
// if-content: schema/sockets.rs  (shared by every host model, D14)
pub struct Sockets {
    /// Number of sigil sockets; 1..=8 (validator V38). The Elder pieces use 1.
    pub count: u8,
    /// Sigil tags a sigil needs at least one of to fit; empty = any sigil (D19).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accepts: Vec<Tag>,
}
// EquipmentData gains:   #[serde(default, skip_serializing_if = "Option::is_none")] pub sockets: Option<Sockets>,

// if-content: schema/sigils.rs  (table `sigils.json`, key = item key of the stone, D13)
pub struct SigilData {
    pub doc: String,                    // author-facing English documentation, required (V55); never shown to players
    pub name: Key,                      // text key (like EquipmentSetData::name); content stores keys only
    pub description: Key,               // PLAYER-facing text key; replaces the English literal in the ViewModel (not `doc`)
    #[serde(default)]
    pub tags: Vec<Tag>,                 // matched against Sockets::accepts
    pub effects: Vec<SigilEffect>,      // at least one (V41)
    /// `false`: ignored while the player is on the Elder Isle. Default true (D25).
    #[serde(default = "yes")]
    pub on_elder_isle: bool,
}

/// A GearModifier (kind, skill, stat, op, value) plus an optional loot target. `value` must be `Fixed` (V41).
pub struct SigilEffect {
    #[serde(flatten)]
    pub modifier: GearModifier,
    /// Only for quantity kinds (`ModifierKind::LootQuantity`); required there, forbidden elsewhere (V41).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<LootTarget>,
}

/// What a quantity effect scales (D15, D35).
pub enum LootTarget {
    Item(Key),            // an item that stays an item (ancient_sigil, elder_bone)
    Currency(Key),        // a currency key from currencies.json (elder_essence)
    AllLoot,              // every item, plus every currency with loot_scalable = true
}
```

```jsonc
// content/sigils.json (base layer): the six shipped stones. Percent values are percentage points, like GearModifier.
{
  "elder_sapphire": { "doc": "XP multiplier: +5% per stone to all XP, applied after boosts, blessing and prestige.", "name": "sigil.elder_sapphire.name", "description": "sigil.elder_sapphire.desc", "tags": ["elder", "gem"],
                      "effects": [ { "kind": "xp", "value": 5 } ] },
  "elder_ruby":     { "doc": "Coin multiplier: +5% per stone to every settled coin source.", "name": "sigil.elder_ruby.name",     "description": "sigil.elder_ruby.desc",     "tags": ["elder", "gem"],
                      "effects": [ { "kind": "coins", "value": 5 } ] },
  "elder_emerald":  { "doc": "Loot multiplier: +5% per stone to ordinary loot quantity (not essence, ancient sigils or elder bones).", "name": "sigil.elder_emerald.name",  "description": "sigil.elder_emerald.desc",  "tags": ["elder", "gem"],
                      "effects": [ { "kind": "loot_quantity", "value": 5, "target": "all_loot" } ] },
  "elder_amethyst": { "doc": "Elder essence multiplier: +5% per stone to elder_essence.", "name": "sigil.elder_amethyst.name", "description": "sigil.elder_amethyst.desc", "tags": ["elder", "gem"],
                      "effects": [ { "kind": "loot_quantity", "value": 5, "target": { "currency": "elder_essence" } } ] },
  "elder_topaz":    { "doc": "Ancient sigil multiplier: +5% per stone to ancient_sigil.", "name": "sigil.elder_topaz.name",    "description": "sigil.elder_topaz.desc",    "tags": ["elder", "gem"],
                      "effects": [ { "kind": "loot_quantity", "value": 5, "target": { "item": "ancient_sigil" } } ] },
  "elder_diamond":  { "doc": "Elder bone multiplier: +5% per stone to elder_bone.", "name": "sigil.elder_diamond.name",  "description": "sigil.elder_diamond.desc",  "tags": ["elder", "gem"],
                      "effects": [ { "kind": "loot_quantity", "value": 5, "target": { "item": "elder_bone" } } ] }
}
// content/equipment.json: each of the 8 Elder pieces (elder_helm, elder_platebody, elder_platelegs, elder_boots, elder_cape,
// elder_shield, elder_signet_ring, elder_amulet) gains  "sockets": { "count": 1 }   (accepts omitted = any sigil)
```

The shipped `tags` (`elder`, `gem`) are not used by any socket today (`accepts` is empty on the Elder pieces); they exist so that a
mod can author a host that takes only `elder` stones. Their exact choice is open (see Open questions).

```rust
// if-content (additive change to the modifier vocabulary, see Open questions and core/modifiers.md):
//   ModifierKind::LootQuantity   // percent kind, default op Add; scales the quantity of loot entries of one target;
//                                // rounding is the stochastic sigil_scaled_qty (never below the input quantity)
// if-core: modifiers/stack.rs
//   ModifierSource::Sigil        // rank() = 45 (D22)
//   ModifierScope::Loot(LootKey) // LootKey = Item(ItemId) | Currency(CurrencyId) | AllLoot; a resolve asks for one concrete target
//   Provenance::Item(sigil key)  // reused; a group built from several different stones carries Provenance::None

// if-core: state/sigils.rs
pub struct SigilState {
    /// Host key -> one slot per socket (`Sockets::count`); `None` = empty socket. Keyed by host key, not by item instance (D17).
    pub embedded: BTreeMap<ItemId, Vec<Option<ItemId>>>,
}

// if-core: modifiers/sigil.rs  (the term builder; pure)
/// Active sigils (host equipped or the host kind's "always active" rule, D16) grouped by (kind, scope-or-target, on_elder_isle).
/// Each group yields ONE term: `Mul(product of the Mul-op factors * (1 + sum of the Add-op percents / 100))` (D20).
pub fn sigil_terms(state: &GameState, content: &Content) -> Vec<Modifier>;

/// Content-derived (computed once at load): every target some sigil entry names. Used for "most specific wins".
pub struct ClaimedTargets { items: BTreeSet<ItemId>, currencies: BTreeSet<CurrencyId> }

/// The quantity multiplier for one loot entry: the Mul-resolved LootQuantity stack of the entry's own target when that target is
/// claimed by ANY sigil entry in content (even with no such stone embedded: then 1.0), else the AllLoot stack when the entry is an item or
/// a loot_scalable currency, else 1.0. Pets and heirlooms (content-derived, F3) always give 1.0. Called only when
/// `SettlementKind::scales_loot_with_sigils()` is true (F2). Feeds `economy::sigil::sigil_scaled_qty(qty, mult, u)`.
pub fn loot_multiplier(stack: &ModifierStack, claimed: &ClaimedTargets, key: LootKey, kind: SettlementKind, ctx: ModifierContext) -> f64;
```

#### Behaviour

1. **Term construction (D15, D20).** For every embedded sigil whose host is active, each `SigilEffect` is a candidate. Candidates group
   by (kind, skill or stat or loot target, `on_elder_isle`). A group yields one `ModifierSource::Sigil` term with `Origin::Earned`:
   `Mul(f)` where `f = (product of the factors of the group's `mul`-op effects) * (1 + (sum of the group's `add`-op values) / 100)`.
   Five stones of the same colour therefore give `Mul(1.25)`, exactly Android's `1.0 + 5 * 0.05` (computed as `1.0 + n * 0.05` in
   `f64`, same operation order, so the bits match). The group is never split into `Add` terms because the stack sums every `Add`
   term before it multiplies (`modifiers/stack.rs`, the compose rule at `:134`); the Android factor is applied **after** boost,
   blessing and prestige multiply, not added to them. The term carries an origin pointer `("sigils", stone key)` (a group built from
   several different stones carries one pointer per contributing stone, or none: registry detail in `modifier-activation.md`) and an
   optional `desc_key` (the stone's `description` key) in the aggregated modifier registry (F7).
2. **Origin.** `Origin::Earned`: Android applies the sigil factors to ironmen (`PlayerRepository.kt:270,:1235,:1262`). Whether the
   stones can be bought by an ironman is the `ironman_allowed` flag of the Elder Isle shop offer (`currencies.md`, D36-D37), not of the
   sigil.
3. **Isle gating (D25).** Each term carries the entry's `on_elder_isle`. The stack skips a term with `on_elder_isle = false` while
   the context says the player is on the Isle (`ModifierContext::on_elder_isle`). The six stones keep `true`, so the Isle behaves as
   in Android: sapphire and ruby and the loot stones apply there. The Isle's own level factor (`elderLevelXpMult`,
   `PlayerRepository.kt:54-55`) is not a sigil and is outside this proposal.
4. **Active hosts (D16, F7).** `sigil_terms` reads the embedding state and, per host: a sigil is active while its host is active; for
   equipment the host stage is `equipped` (not merely owned); a future skill host is always active (the activation model is
   `core/modifier-activation.md`). A host that is not active contributes no terms, but its sigils stay
   embedded (the state is unchanged), so equipping the piece again restores the bonus.
5. **Loot targets (D20, D35).** For one loot entry the resolver picks, in this order: (a) the entry's own target (`Item(key)` for an
   item, `Currency(key)` for a currency key) **if any sigil entry in content names it**, even when no such stone is embedded; the
   multiplier is then that group's term or `1.0`; (b) otherwise the `AllLoot` group when the entry is an item, or a currency with
   `loot_scalable = true`; (c) otherwise `1.0`. Before (a): an entry that is a pet or a heirloom (content-derived, F3) is `1.0`, and
   the whole resolver runs only for settlement kinds that scale loot (F2: `SessionLoot`, `Harvest`). The Elder stones themselves are
   ordinary items under (b) (F3). Rule (a) is what Android does: `scaleLootWithSigils` selects the multiplier by key
   (`PlayerRepository.kt:351-356`), so `ancient_sigil` never takes the emerald bonus even when no topaz stone is embedded. Its
   consequence for mods: a mod that ships a new sigil targeting item X exempts X from emerald in every pack that loads it.
   The multiplier `m` is passed to `sigil_scaled_qty(qty, m, u)`; the engine draws `u` once per entry whose multiplier is not `1.0`,
   in sorted-by-key order (`economy/sigil-scaled-qty.md`).
6. **XP and coins (D20).** The `Xp` stack of a skill gets one `Mul(1 + 0.05 * sapphires)` at rank 45 after Boost2x (10), Blessing (30),
   Pet (35) and Prestige (40) and before Gear (50); the `Coins` stack gets `Mul(1 + 0.05 * rubies)`. Android truncates once at the end
   of the product (`(withPet * boost * sigils.xpMult).toLong()`, `:1235`); the SDK's final truncation is the same, but the product
   is evaluated in rank order, so the floating point association can differ in the last bit; the parity sweep below pins the
   cases where that could change the truncated value.
7. **Embed (D16, D17, D21, D23).** `Command::EmbedSigil { host, socket, sigil }`: fails when the host has no `Sockets`, when `socket
   >= count`, when the sigil is not in `sigils.json`, when its tags do not match a non-empty `accepts`, when the player does not own
   the host (inventory plus equipped), or when the sigil item is not in the inventory (`NotEnough`, `currencies.md` D34). On success,
   one sigil item leaves the inventory, the previous sigil of that socket (if any) goes back to the inventory, the state is
   updated, and the outcome carries `SigilEmbedded { host, socket, sigil, returned }`. Everything is validated before anything
   changes; the whole command is atomic (Android's `embedSigil` is not, `ElderArmorMasterViewModel.kt:170-182`). Embedding the same
   stone that is already there is allowed and is a net zero swap, as in Android.
8. **Remove (D21).** `Command::RemoveSigil { host, socket }` returns the sigil to the inventory and empties the socket; error
   `SocketEmpty` when there was none.
9. **Host loss (D24).** Whenever a command or settlement lowers the owned count of a host (inventory plus equipped) to 0, the
   engine in the same step moves every sigil of that host back to the inventory, deletes its state entry and appends
   `Event::SigilsReturned { host, sigils }` to the outcome. This also covers selling, spending or losing the piece. Moving a piece
   between inventory and an equipment slot is not a loss. Losing one of two copies is not a loss (the state is per host key, D17).
10. **Sockets that shrink.** If content later lowers `count` (a mod or an update), the state entries beyond the new count are
    returned to the inventory on load with a `SigilsReturned` event (the same rule as host loss).

#### Carnival tickets and `loot_scalable` (D35)

Tickets are an inventory item today and the Emerald stone scales every non-targeted key. Which ticket sources go through the scaling
code (traced from `CarnivalRepository.kt:55-58`, `CarnivalViewModel.kt:292,332,395,459,510,573`, `MonumentRepository.kt:47,141-143`,
`CarnivalSimulator.kt:32-66`, `QueuedSessionStarter.kt:1184`):

| Source | Android path | Scaled by emerald today |
|---|---|---|
| Queued carnival session (simulator frames carry `"carnival_ticket"`) | frame items, then a collect path that ends in `applySessionResults` or `applyMultiSkillResultsUnlocked`, both calling `scaleLootWithSigils` (`PlayerRepository.kt:274,:1220`). The exact collect function for skill name `"carnival"` was not read (`HomeViewModel.kt:528,:1579,:1600` only special-case it): `unverified` | yes, if it passes through those functions |
| Active mini-games (ring toss and the others) | `awardTickets` then `playerRepo.addItem("carnival_ticket", n)` (`CarnivalRepository.kt:56-57`); `addItem` has no sigil code (the only sigil references in `PlayerRepository.kt` are the lines listed under Origin) | no |
| Monument daily touch boon `carnival_ticket x10` | `playerRepo.addItemsUnlocked(boon)` (`MonumentRepository.kt:141-143`) | no |

Decided (F5, F2): keep `loot_scalable = true` for `carnival_ticket`, and apply `loot_multiplier` **only to loot rolled by a
`Collect` settlement** (kind `SessionLoot`), never to Grants or awards (shop, quest, minigame award, monument touch, claim). With
that rule:

- queued-session tickets stay scaled (parity), active mini-game awards and monument tickets stay unscaled (parity), so no ticket award
  starts or stops being scaled provided the SDK models the mini-game result and the monument touch as Grants (as `currencies.md` D33
  does) and the carnival simulator's frames as loot;
- the settlement-kind rule (F2) has a side effect that is **not** parity: quest, guild and similar rewards are scaled in Android
  because they are passed through the same `applySessionResults` (`GuildDetailViewModel.kt:134,164` passes `rewards.items`;
  `QuestsViewModel.kt:223-227`). In the SDK they are `Reward` settlements and stop being scaled; house refunds
  (`HouseRepository.kt:692-696`) and the returned seed of a harvest (`FarmingRepository.kt:172-176`) are `Refund` and stop being
  scaled too. Farming **crop yield** stays scaled (`Harvest`). This is Deviation 5; a per-grant flag was considered and rejected
  (Alternatives).
- carnival tickets spent as XP-only redemptions (`CarnivalRepository.kt:46`) pay no loot and are outside the rule (F2).

### Engine integration

- **Commands** (additions to `Command` in `docs/sdk/engine-api.md`, to be added when accepted):

```rust
pub enum Command {
    // sockets and sigils
    EmbedSigil { host: ItemId, socket: u8, sigil: ItemId },
    RemoveSigil { host: ItemId, socket: u8 },
}
pub enum CommandError {
    // ... existing
    NoSockets { host: ItemId },                 // the host model has no `sockets`
    SocketOutOfRange { host: ItemId, socket: u8, count: u8 },
    NotASigil { item: ItemId },                 // no entry in sigils.json
    SigilNotAccepted { host: ItemId, socket: u8, sigil: ItemId },   // tag mismatch with a non-empty `accepts`
    HostNotOwned { host: ItemId },              // D23
    SocketEmpty { host: ItemId, socket: u8 },
    // NotEnough { part: Item(sigil), need: 1, have: 0 } comes from currencies.md D34
}
```

- **Events:**

```rust
pub enum Event {
    // ... existing
    SigilEmbedded { host: ItemId, socket: u8, sigil: ItemId, returned: Option<ItemId> },
    SigilRemoved  { host: ItemId, socket: u8, sigil: ItemId },
    SigilsReturned { host: ItemId, sigils: Vec<ItemId> },     // D24 (and the socket-count shrink, Behaviour 10)
}
```

- **Views** (owned snapshots over FFI; sorting and filtering of the sigil list is only the generic `ViewQuery` of `engine-api`):

```rust
v.sockets(query: ViewQuery) -> SocketsView;      // every host that has sockets
v.sigils(query: ViewQuery) -> SigilListView;      // every sigil entry with the owned count

pub struct SocketsView { pub hosts: Vec<HostSocketsView> }
pub struct HostSocketsView {
    pub host: ItemId, pub owned: bool, pub equipped: bool,
    pub active: bool,                             // equipped (D16); false = the sigils are dormant
    pub sockets: Vec<SocketView>,
}
pub struct SocketView { pub index: u8, pub accepts: Vec<Tag>, pub embedded: Option<ItemId> }
pub struct SigilListView { pub sigils: Vec<SigilView> }
pub struct SigilView {
    pub item: ItemId, pub name: TextRef, pub description: TextRef, pub tags: Vec<Tag>,
    pub owned: u32, pub embedded: u32,            // owned in the inventory / currently embedded (any host)
    pub effects: Vec<EffectView>, pub on_elder_isle: bool,
}
pub struct EffectView { pub kind: ModifierKind, pub skill: Option<SkillId>, pub target: Option<LootTarget>, pub percent_each: f64 }
```

  The totals the UI shows ("+40% XP") come from the existing modifier trace of the `Xp` / `Coins` stack, not from a second sum:
  `sigil` appears as a source with its `Provenance` and `skipped: Option<SkipReason>` (a dormant host or the Isle gate).
- **State touched:** `GameState.sigils` (new), the inventory (embed and remove), and read-only the equipped set and the modifier
  stack. Collect settlement reads the stack for `Xp`, `Coins` and `LootQuantity`.

### Content

- New table `sigils.json` (base layer), new `sockets` on equipment rows. They follow the layer rules of
  `docs/proposals/core/content-types.md` and ADR 0002/0003; a mod can add a row to `sigils.json` and a `sockets` field to an
  equipment row of its own layer.
- Schema change against Android: Android has no JSON for this; the shipped rows above are generated from the literals
  `ElderArmorMasterViewModel.kt:96-103` and `PlayerRepository.kt:330-340`. The six stones keep their Android item keys.
- Text keys for the six names and descriptions replace the English literals (`"Ruby Sigil Stone"`, `"+5% coin drops"`, ...).

#### Validator rules

Ids continue after the V26-V35 of `currencies.md` (V24 and V25 belong to `combat/light-armour.md`). Checked 2026-12-07 against every
proposal under `docs/proposals/`: `currencies.md` uses exactly V26-V35 and no other proposal uses V36 or above, so V36-V41 do not
collide and are kept. Should a proposal accepted ahead of this one claim them, shift these to V42 and up. The F-decisions add no rule:
the settlement kinds are an engine enum and the pet/heirloom exclusion reads existing content.

| Id | Severity | Rule |
|---|---|---|
| V36 | error | A `sigils.json` key is not an item of the item universe (D13). |
| V37 | error | A tag of a sigil or of an `accepts` list breaks the V21 tag shape (empty, surrounding whitespace, duplicate within one list). |
| V38 | error | `Sockets.count` is 0 (omit `sockets` instead) or greater than 8 (typo guard). |
| V39 | warning | An `accepts` tag is carried by no sigil of the merged content (mods may add one, as with the V23 set tags); also when `accepts` is empty and `sigils.json` is empty. |
| V40 | error | One sigil entry has two effects with the same (kind, skill or stat, target, effective op) (the V20 rule applied to sigils); duplicates across different sigil entries are legal (they stack, D20). |
| V41 | error | Effect errors: the V20 list for `kind` / `skill` / `stat` / `op` / `value` ranges; `value` is `Scaled` (heirloom blending is gear-only); a `target` on a kind that is not `loot_quantity`; `loot_quantity` without a `target`; an item target not in the item universe; a currency target not in `currencies.json`; a `loot_quantity` value that is zero or negative (the quantity rounding never goes below the input, so a penalty would silently do nothing); the entry has no effects. |

### Determinism & time

- No clock. No randomness in the term builder. The only roll is the one `sigil_scaled_qty` needs, drawn by the settlement from the
  seeded `Rng` once per entry whose multiplier is not `1.0` in sorted-by-key order, as `economy/sigil-scaled-qty.md` fixes.
- Android reads the equipped state and the flags at each collect; the SDK reads `GameState` at settlement time, so a piece unequipped
  before the collect does not count (D16). Order of the stack terms is by rank, never insertion order.

### Text

- `sigil.<key>.name`, `sigil.<key>.desc` per stone (`TextRef`, from `SigilData.name` / `description`). Snackbar strings
  `elder_armor_stone_embedded`, `elder_armor_missing_stone`, `elder_armor_missing_mats` stay in Android resources and are chosen
  from the events and errors above; the SDK returns data only. `SigilsReturned` needs a client notice text (Android side).

### Persistence

- New field `GameState.sigils: SigilState` (`embedded: BTreeMap<host key, Vec<Option<stone key>>>`). A snapshot version bump
  (`docs/sdk/persistence.md`). The terms are derived at read time and never stored.
- Android import (`import_android_export`), from `PlayerFlags.embedded_sigils` (JSON object piece key to stone key):
  - `embedded[piece] = [Some(stone)]` for every entry whose piece is an equipment with `sockets` (count >= 1) and whose stone is in
    `sigils.json` and fits `accepts`.
  - An entry whose stone is unknown, whose piece has no sockets, or whose piece the player does not own (inventory plus equipped
    after the import) is **not** carried over: the stone is added to the inventory and an import warning
    (`ImportWarning::SigilReturned { host, sigil }`) is recorded, in the spirit of D21/D24. Nothing is destroyed.
  - A piece that is owned but not equipped keeps its sigil (dormant, D16).
  - Rows in the map for a second socket cannot exist in Android (one stone per piece key).
- Saves from earlier SDK snapshots: none contain sigils (D18); the version bump adds an empty map.

### Deviations

1. **Sigils are active only while the host is equipped (D16).** Android applies every embedded stone game-wide regardless of the piece
   (`PlayerRepository.kt:331`, no host check). Reason: bounded power. With the rule, the maximum is eight stones on eight worn pieces,
   and a player cannot keep all eight Elder pieces in the inventory, wear other gear and still keep the full stone bonus. In Android
   a crafted piece that is never worn already carries its stone.
2. **Embedding requires owning the host (D23).** Android's embed only checks that a recipe with that key exists
   (`ElderArmorMasterViewModel.kt:168`). The Android UI only offers crafted rows (`ElderArmorMasterScreen.kt:132-159`), so the
   difference is reachable only through a stale state or the data after losing a piece.
3. **Stones return when the host is lost (D24).** Android leaves the stone embedded in a piece the player no longer has and keeps
   applying it (no check anywhere). The SDK returns the stones and emits `SigilsReturned`.
4. **Most specific wins is decided by content, not by stone presence** (a kept rule, listed only to prevent a misreading):
   `ancient_sigil` (and, by content, `elder_bone`, and the currency `elder_essence`) never take the emerald bonus, as in Android
   (`:351-356`). It is listed here only so the integrator does not read "most specific wins" as "most specific among embedded
   stones". The sole difference is that the claimed set is derived from content, so a mod that adds a stone targeting item X
   exempts X from emerald.
5. **Rewards, refunds and returned seeds are not scaled by emerald (F2, decided).** Quest and guild reward items, house refunds and the
   returned seed of a harvest pass through the shared Kotlin collect functions in Android and are scaled by emerald
   (`QuestsViewModel.kt:223-227`, `GuildDetailViewModel.kt:134,164`, `HouseRepository.kt:692-696`, `FarmingRepository.kt:172-176`). In
   the SDK only settlements whose kind scales loot (`SessionLoot`, `Harvest`) apply the factor; `Reward` and `Refund` do not. Reason:
   a reward is an authored fixed amount, a refund gives back what was spent, and a returned seed scaled above its cost would be a
   free profit loop; "+5% of a quest reward" is a side effect of the shared Kotlin function, not a design choice. Player-visible
   effect: with emerald stones, quest and guild reward item counts, house refunds and returned seeds no longer carry the bonus.
   Crop yield and session loot keep it (parity).
6. **Ruby applies to every settled coin source (Android skips one; F4, decided).** Android adds the coins of a generic skill session through
   `addCoins(coinsFromItems * boostRepo.coinMultiplier)` without the ruby factor (`HomeViewModel.kt:1403-1408`); every coin the SDK
   settles goes through the `Coins` stack, which carries the ruby term. Player-visible effect: those coins grow by up to +40% with
   eight rubies. Reason: one rule, no per-path exceptions (a deliberate deviation).
7. **A single stack, not copies of the rule.** Android counts sapphires in `sigilBonusesFrom` (`:333`), in `isleXpMult` (`:63`) and in
   `sigilXpMult` (`HomeViewModel.kt:2267-2268`); the SDK has one derivation and every preview reads the same stack. Values are
   identical, so there is no player-visible change; the cost is on the Android side (see Call-site changes).
8. **Atomic embed.** Android reads flags, consumes the stone and writes flags in separate calls (`:170-182`); the SDK command validates
   first and mutates once. Not visible to the player except that a failure leaves nothing changed.
9. **Sigil factors compose in rank order.** `(withPet * boost * sigil)` in Android versus the stack's rank order; the maths is the same
   product and only the last bit can differ before the final truncation (Behaviour 6).
10. **Client text says "+5% loot" (F6).** Android's emerald description reads "+5% loot chance" while the code scales quantity
    (`PlayerRepository.kt:335,:347-359`; display text in `ElderArmorMasterViewModel.kt:96-103`). The SDK text key describes what the code
    does. Player-visible effect: the wording only.
11. **Pets and heirlooms are excluded by content (F3).** Not a deviation in effect (Android splits pets out before collect and sets
    heirlooms to 1), listed so the integrator knows the exclusion moves from Kotlin call sites into the engine and into content.

### Alternatives

- **Keep the map as `Map<String, String>` and a fixed list of six stones in code.** Simplest port; rejected by D13-D15: no mods, no other
  host, effects not in the shared vocabulary.
- **Sockets on every item model from the start.** Larger, decided against (D14): the optional field is added to a host model when that
  host is designed.
- **Per-instance embedding.** Needs item instances, which the SDK does not have (D17).
- **Count every embedded stone regardless of the host (Android's rule).** One `if` less, but unbounded power and "ghost" stones
  (D16, D24).
- **Emit one `Add` term per stone.** Simpler builder, but the stack sums `Add` terms with the other sources, so the sigil factor would no
  longer be an independent multiplier on top of boost and blessing; rejected by D20.
- **A `scales_with_loot` flag on `Grant` or per item** so quest and guild rewards keep the emerald bonus. Keeps Deviation 5 away at the
  price of a flag on every grant; **rejected** by the authors (F2): the settlement kind declares whether sigil loot scaling applies.
- **A separate `LootQuantity` stack instead of a new `ModifierKind`.** Less change to the closed modifier vocabulary, but then sigils
  cannot share the validator (V20) and the trace. Alternatively reuse `Yield` (percent, add); that kind is rounded by `roundToInt` for
  prestige yield in Android and would need a second rounding mode; not chosen. **Decided (F1):** the new kind and scope are added.

### Replaces (adoption)

- **Adoption step.** Split by sub-unit (`docs/sdk/bindings.md`, "Android adoption path"):
  - **Step 2 (content):** `sigils.json`, the `sockets` field on the eight Elder pieces, text keys. Android's literals
    (`sigilStones`, the stone display names and effect strings) can be read from content. Needs: `if-content` types and V36-V41.
  - **Step 3 (collect/settlement and modifiers):** the sigil factors on XP, coins and loot move into the engine's collect and the
    modifier stack (`ModifierSource::Sigil`, `LootQuantity`, `ModifierScope::Loot`). Kotlin keeps the embedding state in
    `PlayerFlags.embeddedSigils` and hands it to the engine in the snapshot (dual state). Needs: the modifier stack wired (rank 45),
    `Command::Collect`, `economy::sigil::sigil_scaled_qty` (implemented), the `Rng` port, `currencies.md` `loot_scalable`,
    `SettlementKind` (F2) on the collect, quest, guild, house and farming settlements, and the modifier-activation model (F7).
    Sockets and sigils are not built in the Phase 2 branch (F7).
    At this step the equipped set is part of the snapshot, so D16 holds; `SigilsReturned` (D24) cannot fire because Kotlin still owns
    the inventory: a host sold in Kotlin leaves a dormant entry (not equipped, so no effect) until step 4.
  - **Step 4 (whole engine):** `EmbedSigil` / `RemoveSigil`, the views, `SigilsReturned`, the state in `GameState.sigils`, and the
    import. Needs: Phase 5 engine, `ViewQuery`.
- **Removed from Android:**
  - `PlayerRepository.kt:315-359` (`SigilBonuses`, `sigilBonusesFrom`, `scaleLootWithSigils`): deleted at step 3 (collect calls the
    engine); `sigilScaledQty` (`:83-93`) is a wrapper at step 1 and disappears with the collect.
  - `PlayerRepository.kt:57-81` (`isleXpMult`, `isleFramesXp`): the sapphire half moves to the stack; the elder-level factor stays or
    moves with the Elder Isle XP proposal (not part of this unit).
  - `PlayerRepository.kt:265,270,274,376,382,388-389,421-423,1215,1220,1235,1262,1293`: the sigil multiplications disappear from the
    collect functions (they call the engine).
  - `HomeViewModel.kt:2267-2276` (`sigilXpMult`, `displayStoredXp`'s sigil parameter), `SkillsViewModel.kt:1665-1671`
    (`batchQueueEstimate`'s `sigilMult`), `SkillsViewModel.kt:259,263,551,614,739,855,1029`, `CraftingViewModel.kt:264,529`,
    `HomeViewModel.kt:533,540,1379,1580`, `CombatViewModel.kt:1412`, `DungeonPreviewXp.kt:129`: replaced by the engine's estimate views
    (`preview_session`, the XP trace); no local sigil maths remains.
  - `ElderArmorMasterViewModel.kt:39-54,95-107,162-199` (`SigilStone`, `SigilStoneRow`, the stone table, `embedSigil`, `removeSigil`):
    replaced by `EmbedSigil` / `RemoveSigil` and the views at step 4. The recipes (`:63-80`) and `craft` stay until the crafting
    proposal moves them.
  - `PlayerFlags.embeddedSigils` (`PlayerModels.kt:338-340`): leaves Room at step 4.
  - JSON assets that move to SDK content: none exist; the literals above become `sigils.json` and the `sockets` fields.
- **Stays in Android:** Compose (`ElderArmorMasterScreen.kt`, the stone picker sheet `:167-194`, `SigilEmbedderCard`, Isle chips),
  the ViewModel's `UiState` and snackbars (`elder_armor_*` strings), the craft flow and recipes until moved, Room and `playerMutex`
  until step 4, notification handling of the `SigilsReturned` notice. They are driven by `sockets()` / `sigils()` views and the three
  events instead of local arithmetic.
- **Kotlin-facing surface** (UniFFI as generated, sketch):

```kotlin
// package uniffi.if_ffi
data class SocketView(val index: UByte, val accepts: List<String>, val embedded: String?)
data class HostSocketsView(val host: String, val owned: Boolean, val equipped: Boolean, val active: Boolean, val sockets: List<SocketView>)
data class SocketsView(val hosts: List<HostSocketsView>)
data class EffectView(val kind: ModifierKind, val skill: String?, val target: LootTargetView?, val percentEach: Double)
data class SigilView(val item: String, val nameKey: String, val descriptionKey: String, val tags: List<String>,
                     val owned: UInt, val embedded: UInt, val effects: List<EffectView>, val onElderIsle: Boolean)
data class SigilListView(val sigils: List<SigilView>)

sealed class LootTargetView {
    data class Item(val key: String) : LootTargetView()
    data class Currency(val key: String) : LootTargetView()
    object AllLoot : LootTargetView()
}

sealed class Command {
    data class EmbedSigil(val host: String, val socket: UByte, val sigil: String) : Command()
    data class RemoveSigil(val host: String, val socket: UByte) : Command()
}
sealed class Event {
    data class SigilEmbedded(val host: String, val socket: UByte, val sigil: String, val returned: String?) : Event()
    data class SigilRemoved(val host: String, val socket: UByte, val sigil: String) : Event()
    data class SigilsReturned(val host: String, val sigils: List<String>) : Event()
}
sealed class CommandError : Exception() {
    data class NoSockets(val host: String) : CommandError()
    data class SocketOutOfRange(val host: String, val socket: UByte, val count: UByte) : CommandError()
    data class NotASigil(val item: String) : CommandError()
    data class SigilNotAccepted(val host: String, val socket: UByte, val sigil: String) : CommandError()
    data class HostNotOwned(val host: String) : CommandError()
    data class SocketEmpty(val host: String, val socket: UByte) : CommandError()
    // NotEnough(part, need, have) as in currencies.md
}
interface Engine {
    fun sockets(query: ViewQuery): SocketsView
    fun sigils(query: ViewQuery): SigilListView
    fun execute(cmd: Command): Outcome
}
```

- **Call-site changes:**
  - `ElderArmorMasterViewModel.state` (`:111-145`): builds `rows` from `engine.sockets()` joined with the craft recipes, and
    `sigilStones` from `engine.sigils()` (owned counts and effect text keys) instead of reading `flags.embeddedSigils` and the
    inventory.
  - `ElderArmorMasterViewModel.embedSigil` / `removeSigil` (`:166-199`): call `execute(Command.EmbedSigil(host, 0u, sigil))` and
    `Command.RemoveSigil(host, 0u)`; the `elder_armor_missing_stone` snackbar becomes the `NotEnough` error, and
    `HostNotOwned` / `SocketEmpty` have no Android counterpart (silent returns today).
  - `sigilStoneDisplayName` / `sigilStoneEffect` (`:106-107`) and `ElderArmorMasterScreen.kt:155-156`: resolve `SigilView.nameKey` /
    `descriptionKey` through the text API or the Android string resources.
  - `PlayerRepository.applySessionResults`, `applyElderSessionResults`, `applyElderMultiSkillResults`, `applyMultiSkillResultsUnlocked`:
    each becomes a `Command.Collect`; the four sigil lines disappear. `previewFlatXpGrant` (`:1293`) reads the engine's XP view.
  - `HomeViewModel`, `SkillsViewModel`, `CraftingViewModel`, `CombatViewModel`, `DungeonPreviewXp`: every `sigilXpMult(...)` /
    `isleXpMult(...)` / `isleFramesXp(...)` argument `flags.embeddedSigils` is removed; the numbers come from the engine's preview
    and the collect summary.
  - `ElderIsleShopScreen.kt` / `ElderIsleShopViewModel.kt`: the stones are items granted by the shop offers of `currencies.md`; no
    sigil-specific code.
  - A new Android notice for `Event.SigilsReturned` (toast or snackbar naming the host and the stones).
- **Behaviour change for players:**
  - Embedded stones count only while their piece is worn (Deviation 1). A player with some Elder pieces unworn loses those stones'
    bonuses until the piece is equipped again; the stones are not lost.
  - A piece that is sold or lost returns its stone to the inventory with a notice (Deviation 3). Android keeps the stone embedded
    and active.
  - Quest and guild reward items, house refunds and the returned seed of a harvest no longer receive the emerald bonus (Deviation 5).
    Session loot and crop yield keep it; pets and heirlooms are never scaled (as today).
  - Coins from generic session item maps now receive the ruby bonus (Deviation 6).
  - The emerald stone reads "+5% loot" instead of "+5% loot chance" (Deviation 10).
  - The XP, coin and loot numbers for worn pieces with stones are otherwise identical to Android (+5% per stone, linear, 0..8 stones,
    most specific target wins, `ancient_sigil` unaffected by emerald even without a topaz).
  - The Elder Armour Master screen shows each piece as active or dormant and keeps the same layout otherwise.
- **Data migration:**
  - Room needs no change up to step 3 (`embedded_sigils` stays in `PlayerFlags` and is read into the snapshot).
  - At step 4 `import_android_export` maps `flags.embedded_sigils` as described under Persistence; stones in pieces the player no longer
    owns come back as inventory items with a warning. A snapshot version bump adds `sigils`.

## Parity tests

The Android tests that exist and must pass unchanged against the SDK-backed wrapper (they test the multiplier functions and the
display helpers that become wrappers, not the repository):

- `repository/SigilScaledQtyTest.kt` (the wrapper of `sigilScaledQty`, `economy/sigil-scaled-qty.md`).
- `ui/viewmodel/SapphireXpMainlandTest.kt:28-79` (`sigilXpMult` for eight sapphires `1.40`, empty `1.0`, mixed `1.15`, queue estimate and
  stored summary on mainland versus Isle) and `ui/viewmodel/DisplayParityTest.kt:16-45` (`1.05` for one, `1.1` for two): once
  `sigilXpMult` is a wrapper over the engine's XP trace, they keep asserting the same values.
- `repository/IsleXpDisplayTest.kt:95-114` (four sapphires on the Isle for `isleFramesXp`) and `repository/SapphireFlatPreviewTest.kt:81`
  (eight sapphires in `previewFlatXpGrant`): same values through the engine.
- No Android test covers the stone-to-multiplier map, the per-key loot choice or embed/remove; the checks below are new and the Kotlin
  side gains matching cases that run against both implementations.

New checks (Rust, with a Kotlin harness over `sigilBonusesFrom` for the numeric ones):

- **Numbers per stone, counts 0..8.** For each of the six stones with `n` embedded stones of that colour in `n` distinct hosts, the
  resolved factor equals Kotlin's `1.0 + n * 0.05` (bit for bit in `f64`): `1.00, 1.05, ..., 1.40`. For XP, coins and the four
  quantity targets. For XP and coin payouts, the truncated result for a sweep of base values (1..10_000, a prime step) and a boost
  chain (`xpMultiplier` in `{1.0, 2.0, 2.5}` and prestige `{1.0, 1.25}`) equals Kotlin's `(base * boost * sigil).toLong()`; any
  difference caused by association (Behaviour 6) is listed with the base value and fixed in the rank order or documented.
- **Mixed stones.** Three sapphire, two ruby, one each of emerald, topaz, diamond and amethyst across eight hosts give XP `1.15`,
  coins `1.10`, and the four loot factors `1.05`.
- **Most specific wins.** `elder_essence` (currency) with amethyst x2 and emerald x8 scales by `1.10` only; `ancient_sigil` with emerald x8
  and **no** topaz stays at `qty` (the Android case at `PlayerRepository.kt:351-356`); `elder_bone` takes diamond only; a plain item
  (`oak_log`) takes emerald; `coins` never takes emerald; `carnival_ticket` (`loot_scalable = true`) takes emerald, `slayer_points`
  (`false`) does not.
- **Settlement kinds and exclusions (F2, F3, F5).** With eight emerald stones: a `SessionLoot` and a `Harvest` settlement scale an
  ordinary item and the `elder_ruby` / `elder_sapphire` / `elder_diamond` items (`enemies.json:4063,4122,4181`); `elder_diamond` is
  scaled by emerald, not by the Diamond stone; a `Reward` (quest, guild) and a `Refund` (house refund, returned seed) are unchanged; a
  pet and a heirloom item are never scaled in any kind; a `Grant` of `carnival_ticket` (mini-game, monument touch) is unchanged while
  a queued carnival `SessionLoot` is scaled (subject to the `unverified` carnival collect path). The pet and heirloom exclusion is
  tested by adding a pet and a heirloom to a fixture content pack, not by key.
- **Scaling rounding is pinned.** The multiplier passed to `sigil_scaled_qty` for `(qty = 1, 3 topaz)` is `1.15` and the extra roll
  comes from the settlement `Rng` in sorted-by-key order, once per entry whose multiplier is not `1.0` (statistical: the mean of
  100_000 settlements of `qty = 1` is `1.15 +- 0.005`; no entry is drawn for multiplier `1.0`).
- **Isle gating.** With a test sigil `on_elder_isle = false`, the stack skips its term while `on_elder_isle` is true and shows
  `SkipReason::ElderIsle`; the six shipped stones keep applying on the Isle (sapphire on isle XP with four stones `1.20`, matching
  `IsleXpDisplayTest.kt:95-114`; ruby on isle coins `(coins * 1.05).toLong()`, `PlayerRepository.kt:389`).
- **Host-inactive gating (D16).** A host owned but not equipped contributes no terms and shows `active = false` in the view; equipping it
  restores them with the state unchanged; a host that is only in the inventory (never equipped) is not active either.
- **Embed, replace, remove (D21, D23).** Embedding with no stone in the inventory returns `NotEnough` and changes nothing; embedding into
  a socket that has a stone returns the old stone (inventory count +1, new stone -1); removing returns it; embedding into a host that
  is not owned fails with `HostNotOwned` and changes nothing; embedding a non-sigil item fails with `NotASigil`; a tag mismatch
  against a non-empty `accepts` fails with `SigilNotAccepted`; embedding the same stone is a net-zero swap.
- **Host loss (D24).** Selling or consuming the last copy of an Elder piece with a stone returns the stone and emits one
  `SigilsReturned { host, sigils: [stone] }`; selling one of two copies does nothing; unequipping does nothing.
- **Content.** One positive (the shipped content has no V36-V41 error) and one negative fixture per rule; the shipped rows equal the
  table of Behaviour 1 (six stones, five percent, targets as listed).
- **Android import.** `{"elder_helm": "elder_sapphire", "elder_cape": "elder_ruby", "elder_boots": "elder_unknown", "elder_amulet": "elder_topaz"}`
  with the player owning only `elder_helm` and `elder_amulet`: `embedded = {elder_helm: [sapphire], elder_amulet: [topaz]}`, the ruby
  and the unknown stone are added to the inventory (the unknown one is added as an unknown item with a warning, since nothing is destroyed),
  two warnings are recorded. An empty map imports to an empty state.
- **Isle versus mainland XP composition.** Mainland `(withPet * boost * 1.05).toLong()` versus the stack; Isle `xp * elderLevelFactor *
  1.05` truncated once (the Isle level factor is outside this unit; the test pins that the sigil term is the same `Mul(1.05)`).

## Open questions

Answered by "Decided (2026-12-07)" and no longer open: the `LootQuantity` / `Loot` vocabulary (F1), grants and rewards not scaled (F2,
Deviation 5), ruby on every coin source (F4, Deviation 6), the `loot_scalable` choice for carnival tickets (F5). Still open:

- **Rank 45 stays provisional** until the pets and potions proposals fix their ranks (D22, F7).
- **Equipped items versus the inventory.** "Owns the host" and "last copy leaves the inventory" assume a helper `owns(host)` over
  inventory plus equipped slots; whether equipped items stay in the inventory map is decided in `state-model.md` (not read for this
  proposal): `unverified`.
- **Shipped sigil tags.** `elder` and `gem` are placeholders; the Elder pieces use an empty `accepts`. Choose the tag vocabulary when the
  first host with a non-empty `accepts` is designed.
- **Skill hosts.** D14 says a skill host adds the same `sockets` field; how a sigil on a skill is activated and which slots exist is not
  designed here.
- **Is carnival session collect scaled today?** The `"carnival"` session collect path was not traced to a function
  (`HomeViewModel.kt:528,:1579,:1600` only special-case the name). If it does not reach `scaleLootWithSigils`, queued-session tickets are
  not scaled today either and the `carnival_ticket` flag choice has no parity effect: `unverified`.
- **Per-call-site check of the four `apply*` functions.** Which callers pass items or coins (and so which rewards the sigil factors
  touch) was not read one by one; the list under Callers is by function, not by data flow: `unverified`.
- **Documents outside `proposals/` that should change:** `docs/sdk/state-model.md` (`GameState.sigils`); `docs/sdk/engine-api.md`
  (`EmbedSigil`, `RemoveSigil`, `SigilsReturned`, the `sockets` and `sigils` views); `docs/sdk/crate-layout.md` (Android to Rust table:
  the sigil functions of `PlayerRepository`, `ElderArmorMasterViewModel`); `docs/proposals/core/content-types.md` (rule table V36-V41,
  `sigils.json`, `Sockets`); `docs/proposals/core/modifiers.md` (`ModifierSource::Sigil` rank 45, `LootQuantity`, `ModifierScope::Loot`);
  `docs/proposals/core/currencies.md` (the `loot_scalable` open question is answered here: keep `true` for `carnival_ticket`, loot only,
  F5);
  **to-do (F1):** `docs/proposals/core/modifiers.md` must add `ModifierKind::LootQuantity`, `ModifierScope::Loot` and
  `ModifierSource::Sigil` to its closed vocabulary; `docs/proposals/core/modifier-activation.md` (being written) must carry the sigil
  activation, origin pointer and `desc_key` of F7; the settlement proposals for quests, guild, house and farming must name their
  `SettlementKind` (F2);
  `docs/proposals/economy/sigil-scaled-qty.md` (its multiplier now comes from `loot_multiplier`);
  `docs/proposals/blessings/coin-bonus-attribution.md` (the ruby term is the Sigil source at rank 45, Origin Earned);
  `docs/architecture/decisions/0003-equipment-modifiers-tags-and-sets.md` (the "deferred" list names sigils).
- **Facts not verified:** the exact collect function of skill `"carnival"`; per-call-site arguments of the four `apply*` functions; the
  Elder Isle shop entries after `ElderIsleShopScreen.kt:114`; whether Android sells or otherwise loses Elder pieces (so how often a
  ghost stone exists); the content field that marks a heirloom and the registry field names of `modifier-activation.md`; whether
  `FarmingRepository.kt:172-176` returns the seed through the same function as the yield (read from the decision text only, not
  re-read); `xpMultiplier`'s return type and the exact floating point association in `PlayerRepository.kt:270,:1235`;
  `state-model.md` handling of equipped items.

## Decision log

- `2026-12-07` — open: proposal written against Android `acb5e303`. Decisions D13-D25 and D35 (listed under "Decided design") were
  accepted by the authors before writing and are recorded as the design, not as questions; the open questions above cover only what
  those decisions leave unspecified. Validator ids V36-V41 continue after `currencies.md` (V26-V35).
- `2026-12-07` — open: the authors' final decisions F1-F7 applied (section "Decided (2026-12-07)"): `LootQuantity` / `Loot` vocabulary
  (to-do in `modifiers.md`); loot scaling by settlement kind (`SessionLoot`, `Harvest` scale; `Reward`, `Refund` do not), a documented
  deviation for quest and guild rewards, house refunds and returned seeds; stones count as loot, pets and heirlooms never, derived
  from content; ruby on every coin source (deviation); carnival tickets scaled only in `Collect` loot; client text "+5% loot";
  alignment with the modifier-activation design (`Sigil` rank 45 provisional, `Origin::Earned`, `on_elder_isle`, origin pointer,
  `desc_key`); sockets not built in Phase 2, order of work fixed. Validator ids re-checked: V36-V41 kept, no collision. The decision
  value stays `open` because nothing is implemented. Earlier text was changed in place where a decision replaced it
  (D35, Behaviour 1/4/5, carnival section, Deviations 5/6/10/11, Alternatives, Open questions).
- `2026-12-07` — naming rule applied: `SigilData.doc` is the required author-facing field (V55, `core/content-reference.md`); `description`
  stays the player-facing text key.
- `2026-12-08` — D25 revised by the pre-Phase 3 grilling (decision stays `open`): the per-entry `on_elder_isle` field is replaced by a tag
  (for example `mainland_only`) that the Elder Isle realm sphere blocks; stones without the tag keep applying on the Isle. Design to come in
  `core/spheres-and-effects`.
