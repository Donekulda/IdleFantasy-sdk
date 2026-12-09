# Proposal: Spheres, effects and the policy (ironman, Elder Isle, boosts, blessings, potions)

- **Decision:** accepted (2026-12-08, see Decision log)
- **Fidelity:** reinterpreted
- **Reference:** IdleFantasy-android @ `acb5e303`
- **Owns:** spheres, the active set, the policy, effects (apply, extend, refresh, upgrade, the active-set side of expiry), consumables and
  the pouch. Time (`GameTime`, cycles, heartbeat, warp, offline settlement, the traits `offline_settlement` and `clock_trust`) is
  [`core/game-clock`](game-clock.md); chances, entropy, luck intervention and the `Rolls` helpers are [`core/entropy`](entropy.md). Those
  are linked, not restated here.
- **Marking:** anything this proposal adds beyond the decisions of 2026-12-08 is tagged **proposed addition, authors decide** where it
  appears and listed once under Open questions 9.

## Origin

- **Source:** no single class. The behaviour is spread over
  - the ironman flag `PlayerFlags.ironman` (`app/src/main/kotlin/com/fantasyidler/data/model/PlayerModels.kt:312-315`) and its checks in
    `repository/BoostRepository.kt:28-48`, `repository/PlayerRepository.kt:1216,1288,2312-2348`, `ui/viewmodel/HomeViewModel.kt:749-760`
    and about 40 further sites (catalogue below);
  - the Elder Isle flags `onElderIsle` (`PlayerModels.kt:326-329`), `SkillSession.isElderSession` (`data/model/SkillSession.kt:86`,
    `PlayerModels.kt:572-579`), `sessionIsIsleByActivity` (`HomeViewModel.kt:100-123`) and the Isle guards in `BoostRepository.kt:238-245`,
    `HomeViewModel.kt:147-168,1039-1098,1382-1419`, `QueuedSessionStarter.kt:107-134,510-527`, `PlayerRepository.kt:49-79,361-442`;
  - the timed bonuses: purchased XP boost `xpBoostExpiresAt` (`PlayerModels.kt:41`, `PlayerRepository.kt:1297-1346`), post-prestige boosts
    `prestigeXpBoosts` (`PlayerModels.kt:220`, `PlayerRepository.kt:1425-1431`), church blessings (`PlayerModels.kt:146-148`,
    `ChurchRepository.kt:34-63,108-157`, `MonumentRepository.kt:106-138`, `TownRepository.kt:146-160`);
  - potions (`ui/viewmodel/CombatViewModel.kt:756-762`, `TowerViewModel.kt:341-344`, `QueuedSessionStarter.kt:892-895,1011-1013`,
    `BoostRepository.kt:199-208`, `GameDataRepository.kt:261-268`, `assets/data/recipes/herblore.json`);
  - expiry notifications (`repository/BuffNotificationScheduler.kt:16-50`, `receiver/BuffAlarmReceiver.kt`, `receiver/BootReceiver.kt:46-47`,
    `SaveSlotRepository.kt:415-421`).
- **Kind:** repository logic and ViewModel logic (guards repeated at call sites), plus one JSON asset (`assets/data/blessings.json`).
- **Purpose:** the player sees different rules depending on who and where they are: an ironman has no purchased boosts, the Isle is walled
  off from mainland bonuses, a boost or blessing is on for a while. Android encodes each as a boolean or a timestamp checked ad hoc.
- **Behaviour:**
  1. **Ironman** is a permanent bool chosen on the creation sheet (`PlayerRepository.kt:923-945`, `createDefaultPlayer` `:2225-2240`; never
     written afterwards, `PlayerModels.kt:312-315`). An imported ironman save whose signature does not match is demoted to a regular
     character (`PlayerRepository.kt:1916-1950`). What it switches off (all verified by reading the lines named):

     | What | Rule for an ironman | Source |
     |---|---|---|
     | Purchased 2x XP boost | factor 1 (the post-prestige boost stays: "earned") | `BoostRepository.kt:32-34,45` |
     | Church XP and coin blessing | multiplier 1; activating one is refused (`IronmanBlocked`). **DEFENSE blessings stay allowed and active** (`defBonus` has no ironman check) | `ChurchRepository.kt:113-115`, `HomeViewModel.kt:757-758`, `PlayerRepository.kt:1216,1288` |
     | Prayer cape multiplier of a blessing | 1 | `PlayerRepository.kt:2319,2330` |
     | Cape XP / yield / coin bonus | `resolveCapeMultiplier` returns 1.0 | `PlayerRepository.kt:2348`, call sites `HomeViewModel.kt:539,1123,1276,1350,1411`, `SlayerRepository.kt:176,229`, `WorkerQueuedSessionStarter.kt:86-91`, `BoneAltarViewModel.kt:129-137`, `FarmingRepository.kt:150` |
     | Pets | only `aether_hatchling` boosts; all others inert (the Golden Goose coin multiplier too) | `simulator/PetBattle.kt:59-63`, `HomeViewModel.kt:759` |
     | Tower XP/coin bonus | 1.0 | `HomeViewModel.kt:1005-1006`, `TowerViewModel.kt:547-548` |
     | Shop buying, inn workers and daily food | blocked (selling allowed) | `ShopViewModel.kt:102,523,616`, `InnViewModel.kt:50,91,118` |
     | Seasonal tier XP boost; monument touch blessing boon | skipped; the touch rolls an item boon instead | `SeasonalEventRepository.kt:349-351`, `MonumentRepository.kt:113-115` |
     | Race change; prestige point cap | race locked from creation; cap counts only the own race's nodes | `PlayerRepository.kt:960-976`, `simulator/PrestigeBoosts.kt:129-137,150`, `PlayerRepository.kt:1384` |
     | Session clock trust (monotonic anchor) | enforced only for ironmen | `SessionRepository.kt:233-252,320` (belongs to `core/game-clock`) |
     | Hidden achievement `IRON_WILL` | earned by finishing the story as ironman | `HiddenAchievements.kt:306` |

     Prestige effects (xp_pct, yield, flow, combat stat) are earned and apply to an ironman (`BoostRepository.kt:43-45`).
     The prediction helpers repeat the guards: `predictionXpMult` returns 1.0 for ironman and Isle (`BoostRepository.kt:238-245`),
     `blessingXpPercent` returns 0 (`SkillsViewModel.kt:1657-1661`); the issue behind them (#1930) was exactly a prediction that
     disagreed with the payout.
  2. **Elder Isle.** The player toggles `onElderIsle` with Set Sail / Return, refused while any session runs or before the Isle is unlocked
     (`HomeViewModel.kt:2017-2035`). A session is stamped `isElderSession` at enqueue; collection keys on the stamp or on the activity key
     (`HomeViewModel.kt:100-123`). What the Isle applies and skips (verified):

     | Applies on the Isle | Source |
     |---|---|
     | Separate skill pool `elderSkillXp` / `elderSkillLevels` (levels gate isle activities, combat uses elder levels) | `PlayerModels.kt:330-334`, `QueuedSessionStarter.kt:86,99-100`, `ElderSkills.kt:11-21` |
     | XP x `1 + 0.05 x (elder level - 1)` and x `1 + 0.05 x sapphires` | `PlayerRepository.kt:54-63,380-386,422` |
     | Sigil stones: ruby coins, emerald/amethyst/topaz/diamond loot (coins of single-skill isle sessions are dropped: items without `coins`) | `PlayerRepository.kt:330-359,388-389`, `HomeViewModel.kt:1391` |
     | Session length from elder Agility only | `QueuedSessionStarter.kt:522-527`, `CombatViewModel.kt:764-801` |
     | Combat: gear stat bonuses, prestige combat-stat bonus, defence blessing, pet boost are **not** gated on the Isle (`unverified` whether intended) | `CombatViewModel.kt:702-709,775-789` |

     | Skipped on the Isle | Source |
     |---|---|
     | 2x boost, post-prestige boost, church XP blessing, coin blessing, Goose pet | `HomeViewModel.kt:895,1389-1402,1041-1098`, `PlayerRepository.kt:361-408` |
     | Cape awards and cape multiplier, heirloom mirroring, prestige xp/yield/flow | `PlayerRepository.kt:361-366,405-409`, `HomeViewModel.kt:1386-1388` |
     | Tool efficiency, gem chance, pet boost percent, pet drops (gathering, smithing, cooking, agility) | `QueuedSessionStarter.kt:115-134,637-640,799-804,812-815` |
     | Mainland agility, session floor reduction, town duration multiplier | `QueuedSessionStarter.kt:510-527`, `CombatViewModel.kt:787-801` |
     | Quest, guild, seasonal, story hooks of a collected session (the Isle branch returns before them) | `HomeViewModel.kt:1389-1402` against `:1420-1456` |

     The Isle is therefore a hard-coded whitelist by omission. The SDK today does the opposite: gear and tool terms are built with
     `on_elder_isle: true` (`crates/if-core/src/modifiers/gear.rs:41`, `modifiers/tool.rs:137`), so tool efficiency would apply on the Isle.
  3. **Timed bonuses are evaluated at collect time, not at session start.** `xpBoostFactor(skill, flags, now = System.currentTimeMillis())`
     (`BoostRepository.kt:32-34`), `ChurchRepository.activeBlessing` (`:34-38`) and `applyMultiSkillResultsUnlocked` (`PlayerRepository.kt:1235`)
     read the clock when the player collects; sessions are simulated at start into 60 one-minute frames (`core/game-clock`). So a boost that
     expired between start and collect pays nothing and one bought after the session ended but before collect pays in full. Queue estimates
     capture the multiplier at queue time (`xpBoostMultAtQueue`, `HomeViewModel.kt:622`). Mid-session expiry has no code path.
  4. **Purchased XP boost.** 2.5 M coins, 48 h, refused while active, one purchase per weekly reset (`PlayerRepository.kt:1302-1326,1738-1739`);
     the seasonal reward extends a running boost (`:1332-1344`). **Post-prestige boost:** 48 h per skill, a plain overwrite of that skill's
     entry (`:1425-1431,1742`).
  5. **Blessings.** 27 entries, types XP (multiplier 1.05..1.50), DEFENSE (flat 2..35), COINS (bonus 0.08..0.25)
     (`assets/data/blessings.json:2-31`, `data/json/BlessingData.kt:7-17`). Duration = `(24 h + building extras + 6 h monument stage 3) x
     (1 + prestige pct / 100)` (`TownRepository.kt:153-160`, `BoostRepository.kt:190-192`, `ChurchRepository.kt:142-143`), fixed at
     activation. Activation: another blessing running refuses (`AlreadyActive`); the same one running extends (`expires + duration`); none
     running starts at `now + duration` (`ChurchRepository.kt:108-157`). The monument touch adds 2 h to whichever blessing runs, or starts
     `blessed_focus` for 2 h (`MonumentRepository.kt:115-137`). Prestiging prayer below a blessing's level downgrades it to the strongest
     same-type blessing, keeping the expiry (`PlayerRepository.kt:1455-1470`). The prayer cape scales the blessing (`ChurchRepository.kt:55-63`).
  6. **Potions** are items made by herblore with `effects` (flat stat map), plus generated `enhanced_*` variants at 2x
     (`GameDataRepository.kt:261-268`). Exactly one potion is chosen per combat session; it is **removed from the inventory when the session
     starts** and its flat bonuses are passed to the simulator for the whole session (`CombatViewModel.kt:758-762`, `TowerViewModel.kt:341-344`,
     `QueuedSessionStarter.kt:892-895,1011-1013`); the remembered choice is `flags.activePotionKey` (`CombatViewModel.kt:758`). The herblore
     perk adds a flat bonus per stat (`BoostRepository.kt:199-208`). Potions never fail.
  7. **Notifications.** One alarm per boost and per blessing, replaced on every change, rescheduled on boot and on character switch
     (`BuffNotificationScheduler.kt:16-50`, `BootReceiver.kt:46-47`, `SaveSlotRepository.kt:415-421`).
- **Inputs / data:** `PlayerFlags` fields above, `blessings.json`, `herblore.json`, `buildings.json` (`extra_blessing_hrs`), prestige trees.
- **State & side effects:** writes `PlayerFlags` through `PlayerRepository`; schedules and cancels alarms.
- **Callers:** see Call-site changes.
- **Platform coupling:** `System.currentTimeMillis()` as a default argument, `AlarmManager`, Hilt, Room-stored JSON flags.

## Proposal

- **Target:** `if-content` (new tables `spheres.json` and `effects.json`; `schema/sphere.rs`, `schema/effect.rs`, `schema/policy.rs`;
  `Requirement` leaves `InSphere` and `EffectActive` (proposed addition); traits `consumable`, `container` and the sphere traits in `traits.rs`; `EquipSlot::Pouch`;
  validator rules V60-V66, continuing after V56-V59 of [`core/entropy`](entropy.md)) and `if-core` (new module `active/`: `set.rs` the active set,
  `policy.rs` compiled rules, decisions and the cache, `effects.rs` apply/extend/refresh/upgrade/expiry; `modifiers/stack.rs` loses
  `Origin`, `on_elder_isle` and `ModifierContext`). Engine commands and views are Phase 5; the code lands inside Phase 3.
- **Replaces:**
  - **Adoption step:** step 3 ("collect/settlement and modifiers", `docs/sdk/bindings.md`). The policy query and the active-set view can
    ship earlier as read-only data at step 2 (content swap: `blessings.json` becomes `effects.json`), but the stored state they replace lives
    in Room until step 3. Needs before step 3: the game clock (`core/game-clock`: `GameTime`, cycles, `Work::EffectEnd`), the seeded `Rng` and
    `Chance` (`core/entropy`), `Grant` (`core/currencies`), session planning that takes the active set at start.
  - **Removed from Android (at step 3):** `BoostRepository.kt:24-245` (`xpBoostFactor`, `xpMultiplier`, `predictionXpMult` and the
    ironman/Isle guards of every accessor); `ChurchRepository.kt:34-63` (`activeBlessing`, multipliers, `effectiveMagnitude`) and the
    activation rules `:108-157`; the guards `PlayerRepository.kt:1216,1288,1302-1346,1425-1431,1455-1470,2312-2398` (`blessingPrayerCapeMult`,
    ironman branch of `resolveCapeMultiplier`, `activateXpBoost`, `grantXpBoost`); `PlayerRepository.kt:54-63` and the Isle routing
    `:361-442` (the elder pool); `HomeViewModel.kt:100-123,147-168,749-760,884-902,1039-1098,1382-1419` (the Isle and ironman branches of
    collect); `SkillsViewModel.kt:258-267,1657-1661`; `QueuedSessionStarter.kt:107-134,168-181,510-527`; `PetBattle.boostingPets`
    (`PetBattle.kt:59-63`); `MonumentRepository.kt:106-138` (blessing part); `TownRepository.kt:146-160`; the ironman checks in
    `ShopViewModel.kt:523,616`, `InnViewModel.kt:91,118`, `SeasonalEventRepository.kt:349-351`; `ChurchViewModel.kt:44-45,87,105`. JSON
    assets that move: `assets/data/blessings.json` (folds into `effects.json`), the potion effects of `recipes/herblore.json` (become the
    `consumable` trait plus effects). Android classes `BlessingActivateResult`, `XpBoostPurchaseResult` stay as thin result mappers.
  - **Stays in Android:** Set Sail / Return button and the isle welcome splash; the character creation sheet (it calls
    `Command::CreateCharacter { game_mode }`); the Church, Shop, Inn, Bonuses and pouch Compose screens and their ViewModels' UI state;
    all text (names come from keys); `BuffNotificationScheduler`, `BuffAlarmReceiver`, `BootReceiver` (driven by `next_wakeup()` and the
    `LeftActiveSet` event instead of a per-effect alarm); the save signature demotion of imported ironman saves until step 4 (Open questions);
    Room until step 4.
  - **Kotlin-facing surface** (UniFFI, coarse: one view per screen refresh, one decision query):

```kotlin
// uniffi.if_ffi
sealed class ActiveRef { data class Sphere(val sphere: String) : ActiveRef(); data class Effect(val effect: String) : ActiveRef() }
sealed class UntilView { data class At(val tick: ULong) : UntilView(); object SessionEnd : UntilView(); data class Charges(val left: UInt) : UntilView() }
data class ActiveEntryView(val source: ActiveRef, val sinceTick: ULong, val until: UntilView?, val param: String?,
                           val endsAtMs: Long?)           // wall estimate at the current heartbeat rate; null without an end
data class ActiveSetView(val version: ULong, val entries: List<ActiveEntryView>)

// APPLY_EFFECT, TRAVEL, UNEQUIP, USE_ITEM, EDIT_POUCH, HIRE, CHANGE_RACE are proposed additions (Open question 9)
enum class PolicyAction { APPLY_MODIFIER, APPLY_EFFECT, BUY, SELL, TRADE, EARN, ENTER, TRAVEL, START_ACTIVITY, EQUIP, UNEQUIP,
                          USE_ITEM, EDIT_POUCH, HIRE, CHANGE_RACE }
data class PolicyQuery(val action: PolicyAction, val table: String, val key: String)
sealed class ReasonView {
    data class Sphere(val sphere: String, val ruleIndex: UInt) : ReasonView()   // a content rule
    data class Locked(val lock: LockReason) : ReasonView()                      // engine lock, e.g. combat session running
}
data class DecisionView(val allowed: Boolean, val reason: ReasonView?)

sealed class Command { /* additions */
    data class ApplyEffect(val effect: String, val param: String?) : Command()
    data class Travel(val realm: String) : Command()
    data class UseItem(val item: String, val param: String?) : Command()
    data class SetPouch(val slot: UInt, val item: String?, val qty: UInt) : Command()
}
sealed class Event { /* additions */
    data class EnteredActiveSet(val entries: List<ActiveRef>) : Event()
    data class LeftActiveSet(val entries: List<LeftView>) : Event()       // one event per cycle boundary with changes
    data class EffectFailed(val effect: String, val reason: FailReason) : Event()
}
data class LeftView(val source: ActiveRef, val why: LeftWhy)              // EXPIRED, CHARGES_USED, REPLACED, REQUIREMENT_LOST, ENDED
enum class LockReason { COMBAT_SESSION }
sealed class CommandError { /* additions */ data class Denied(val reason: ReasonView) : CommandError()
    data class GroupOccupied(val active: String) : CommandError(); object NotConsumable : CommandError() }
class Engine {
    fun activeSet(): ActiveSetView
    fun decide(query: PolicyQuery): DecisionView       // cached per active-set version
    fun modifierBreakdown(kind: ModifierKind, scope: ModifierScope): ModifierBreakdown   // core/modifiers; skipped = Sphere(id) | OtherScope
}
```

  - **Call-site changes:**

| Android caller | Now calls |
|---|---|
| `BoostRepository.xpMultiplier/xpBoostFactor/predictionXpMult` and all ~30 accessors (`BoostRepository.kt:24-245`) | not called; session planning and settlement resolve the stack; previews use `modifierBreakdown` of the same stack |
| `HomeViewModel.collect` (`:725-1098,1382-1419`) | `Command::Collect`; the Isle and ironman branches vanish; the summary's boost and church split (`collectSkillDisplayXp`, `splitCoinBonus`, `:141-168`) reads the settlement's attribution |
| `SkillsViewModel.kt:258-267,549,612,737,853,1001` previews | `modifierBreakdown`; `blessingXpPercent` becomes `blessing_xp_percent` asking the policy |
| `CraftingViewModel.kt:266,527`, `BoneAltarViewModel.kt:124-141`, `TowerViewModel.kt:547` | `modifierBreakdown` / settlement |
| `ChurchViewModel` + `ChurchRepository.activateBlessing` | `Command::ApplyEffect(effect)`; bone payment stays a church rule; errors `Denied`, `GroupOccupied` map to the old `BlessingActivateResult` |
| `PlayerRepository.activateXpBoost` / shop offer (`ShopViewModel.kt:623`) | offer with `Grant::Effect { Apply }`; "already active" is `requires: not(effect_active)`, weekly limit is the `Limit` of `core/currencies` |
| `SeasonalEventRepository.kt:351`, `MonumentRepository.kt:115-137`, prestige (`PlayerRepository.kt:1430`) | `Grant::Effect` `Extend` / `Apply`; ironman skip becomes a policy denial |
| `CombatViewModel.kt:756-762`, `TowerViewModel.kt:341`, `QueuedSessionStarter.kt:892,1011` | pouch loaded once with `SetPouch`; session start reads it |
| `HomeViewModel.kt:2017-2035` (sail) | `Command::Travel` |
| `ShopViewModel.kt:523,616`, `InnViewModel.kt:91,118` | `decide(BUY, ...)`, UI shows `reason` |
| `BuffNotificationScheduler`, `BootReceiver`, `SaveSlotRepository.kt:415-421` | one alarm at `next_wakeup()`; no per-buff scheduling |
| `PetBattle.boostingPets` callers (`CombatViewModel.kt:1316`, `TowerViewModel.kt:249`, `BoneAltarViewModel.kt:257`, `SkillsViewModel.kt:1622`, `CraftingViewModel.kt:470`, `QueuedSessionStarter.kt:1233,1241`) | pet source filtered by the policy inside the stack |

  - **Behaviour change for players:**
    1. **Session start snapshot** (Deviation 1): a boost or blessing is measured when the session starts, not when it is collected. A boost
       that ends before collect still pays for sessions started under it; one bought after the start does not apply to that session.
    2. **Expiry up to one cycle late** (default one game minute), never early (`core/game-clock`).
    3. **Elder Isle:** depends on the rule the authors choose (Open question 1); with option A none for shipped content, with the
       current SDK behaviour (gear and tool terms apply) tool efficiency would newly apply on the Isle.
    4. **Potions:** removed when the session settles instead of when it starts (proposed addition, Open question 4); the pouch persists and
       holds several (decided); shipped potions keep `fail_chance` 0, so nothing fails.
    5. **Ironman:** none intended; the table above is reproduced, including DEFENSE blessings and the `aether_hatchling` exception.
       Prediction and payout can no longer disagree.
    6. **Blessing conflict:** none under the provisional `block` placeholder (Android's `AlreadyActive`); if the authors choose to replace a
       different active blessing (Open question 2) a player could switch blessings, which Android refuses.
  - **Data migration:** needs `import_android_export`. `ironman` -> `Sphere(ironman)` entry (`since` creation, no end), absent -> base
    `standard` game mode; `on_elder_isle` -> `Sphere(elder_isle)` or `Sphere(mainland)`; `xp_boost_expires_at`, `active_blessing_key` +
    `_expires_at`, `prestige_xp_boosts[skill]` -> active-set entries whose `Until::At` is the stamp converted by the migration rule of
    [`core/game-clock`](game-clock.md) (expired ones dropped; `param` = skill); `xp_boost_last_purchase_at` -> the weekly `Limit` counter; `active_potion_key` -> pouch slot 0 (qty 1 if
    owned; no pouch item exists, so the importer places a base pouch item `unverified`); `isElderSession` on stored sessions -> the session's
    realm. No Room change before step 4 (the wrapper keeps writing the old flags and the engine receives a snapshot).
- **Shape:** types and signatures only.

```rust
// if-content: schema/sphere.rs  (table spheres.json; ids per ADR 0006)
pub struct SphereId(/* typed id */);   pub struct EffectId(/* typed id */);   pub struct GroupKey(/* typed id */);
#[serde(rename_all = "snake_case")] pub enum SphereKind { GameMode, Realm, Event }
/// The four kinds are decided (chosen_at_start, travel, timed/calendar, always). Proposed addition: the type NAME `SphereActivation`,
/// because `Activation` already means the item stage in core/modifier-activation.
pub enum SphereActivation {
    ChosenAtStart,                  // game modes; stored in the save, never changes
    Travel { requires: Requirement },   // realms; entered by Command::Travel
    Timed(CalendarWindow),          // events; the window is a calendar rule, edges are Work::SphereWindow (core/game-clock)
    Always,
}
/// Proposed addition: no decision and no other proposal defines the fields of a calendar window. Sketch; this proposal owns the type,
/// core/game-clock converts it to game time. `from > to` crosses the new year. Months and days on the wall calendar of the `Clock` port.
pub struct CalendarWindow { pub from: MonthDay, pub to: MonthDay }
pub struct MonthDay { pub month: u8, pub day: u8 }
pub struct SphereData {
    pub doc: String,                       // author-facing, required
    pub display_name: TextRef,
    pub kind: SphereKind,
    pub group: Option<GroupKey>,           // kind Realm uses group "realm": exactly one member active
    pub activation: SphereActivation,
    pub extends: Vec<SphereId>,            // inherits rules, modifiers, traits; acyclic (validator)
    pub rules: Vec<PolicyRule>,
    pub modifiers: Vec<SphereModifier>,    // like GearModifier; source Sphere
    pub traits: Traits,
}

// if-content: schema/policy.rs
pub enum RuleEffect { Allow, Deny }
/// Closed in code. New actions are code changes. Decided examples: ApplyModifier, Buy, Sell, Trade, Earn, Enter, StartActivity, Equip.
/// Proposed additions: ApplyEffect, Travel, Unequip, UseItem, EditPouch, Hire, ChangeRace.
#[non_exhaustive] pub enum Action { ApplyModifier, ApplyEffect, Buy, Sell, Trade, Earn, Enter, Travel, StartActivity, Equip,
                                    Unequip, UseItem, EditPouch, Hire, ChangeRace }
/// Content. Everything optional is "any". Decided: table, keys, tags, sources. Proposed additions: `kinds`, and `except`, which
/// subtracts a nested selector (needed for "all pets but one").
pub struct Selector {
    pub table: Option<TableName>, pub keys: Vec<Key>, pub tags: Vec<Tag>,
    pub sources: Vec<ModifierSource>,      // for ApplyModifier: the term's source class
    pub kinds: Vec<ModifierKind>,
    pub except: Option<Box<Selector>>,
}
pub struct PolicyRule { pub effect: RuleEffect, pub action: Action, pub selector: Selector, pub doc: String }

// if-content: requirement.rs  new leaves
//   InSphere(SphereId)      the sphere is in the active set
//   EffectActive(EffectId)  the effect is in the active set (needed for "boost already running"); proposed addition

// if-content: schema/effect.rs  (table effects.json)
pub enum Lasts { For(ContentDuration) /* game seconds, minutes or hours, never ticks; type owned by core/game-clock */, Charges(u32), Session }
pub enum Refresh { Extend, Replace, Stack }
/// Proposed addition (Open question 2): what applying a member does while another member of the group is active.
/// The default is NOT decided: `Block` is Android's behaviour and a placeholder, the decision text assumed `Replace`.
pub enum GroupConflict { Block, Replace }
pub struct EffectData {
    pub doc: String, pub display_name: TextRef,
    pub lasts: Lasts,                       // duration resolved at entry (decided); through the stack kind EffectDuration (proposed addition)
    pub group: Option<GroupKey>,            // at most one active per group
    pub group_conflict: GroupConflict,      // proposed addition
    pub refresh: Refresh,                   // when the same effect is applied again while active
    pub stack_max: u32,                     // only for Refresh::Stack, validator: >= 1
    pub upgrades_to: Option<EffectId>,      // tier chain
    pub requires: Requirement,              // proposed addition: lost -> downgrade along the chain, see Behaviour of effects
    pub modifier_source: EffectSourceClass, // proposed addition: Boost2x | PostPrestigeBoost | Blessing | Effect, keeps the 2026-12-06 trace order; rank provisional
    pub modifiers: Vec<SphereModifier>, pub rules: Vec<PolicyRule>, pub traits: Traits, pub tags: Vec<Tag>,
}

// if-core: active/set.rs
pub struct ActiveSet { entries: Vec<ActiveEntry>, version: u64 }
pub struct ActiveEntry { pub source: ActiveSourceId, pub since: GameTime, pub until: Option<Until>, pub param: Option<Key> }
pub enum ActiveSourceId { Sphere(SphereId), Effect(EffectId) }       // the name core/game-clock already uses in Work::EffectEnd
pub enum Until { At(GameTime), SessionEnd, Charges(u32) }
impl ActiveSet {
    pub fn version(&self) -> u64;           // bumped once per change batch (several expiries at one boundary = one bump)
    pub fn apply(&mut self, e: &EffectData, id: &EffectId, now: GameTime, lasts: GameSpan, param: Option<Key>) -> Result<Applied, ApplyError>;
}
pub enum EffectOp { Apply, Extend(GameSpan), Refresh, Upgrade }
pub enum EffectRef { Effect(EffectId), ActiveInGroup { group: GroupKey, otherwise: EffectId } }   // proposed addition: the monument touch needs the group form
// core/currencies: GrantPart gains  Effect { target: EffectRef, op: EffectOp }

// if-core: active/policy.rs
pub struct Decision { pub allowed: bool, pub reason: Option<Reason> }
pub enum Reason { Sphere { sphere: ActiveSourceId, rule: u16 }, Locked(LockReason) }
pub struct Policy { /* compiled per active-set version: ordered rule list, SourceMask per source */ }
impl Policy {
    pub fn compile(set: &ActiveSet, content: &Content) -> Policy { todo!() }
    pub fn decide(&self, action: Action, table: &TableName, key: &Key, content: &Content) -> Decision { todo!() }   // cached by (action, table, key)
    pub fn deny_mask(&self, term: &Modifier) -> SourceMask { todo!() }   // computed once when a term is pushed
}
pub struct SourceMask(SmallVec<[u64; 1]>);   // one bit per active source with rules; one word covers 64

// if-core: modifiers/stack.rs  (changed)
// removed: Origin, Modifier::origin, Modifier::on_elder_isle, ModifierContext { ironman, on_elder_isle }
pub struct Modifier { pub kind: ModifierKind, pub source: ModifierSource, pub scope: ModifierScope, pub op: Op,
                      pub provenance: Provenance, pub deny: SourceMask }
pub enum SkipReason { Sphere(SphereId), OtherScope }             // as decided (Q20), first match in the fixed order of the active set;
                                                                 // an effect-owned denial cannot be named yet (Open question 9, k)
impl ModifierStack { pub fn resolve(&self, kind: ModifierKind, scope: &ModifierScope, base: Option<f64>, active: &Policy) -> Resolved { todo!() } }

// traits.rs additions (closed set; each trait names its owner)
// Consumable { effect: EffectId, usable_in: Vec<UsableIn /* Combat | Outside */>, auto_use: Option<Requirement>,
//              fail_chance: Chance, on_fail: FailureOutcome }
// Container  { accepts: Vec<Tag>, slots: u32, stack_max: u32 }
// SeparateSkillPool { pool: PoolId }          (Elder Isle sphere)
// OfflineSettlement { strategy: .. }, ClockTrust { tolerance } (game-mode spheres; defined in core/game-clock)
// RaceLocked, PrestigeCapOwnRace (Ironman sphere; replace PrestigeBoosts `ironman: bool`)
pub struct FailureOutcome { pub grants: Vec<Grant>, pub table: Option<WeightedTable<Vec<Grant>>> }   // default: both empty, cost consumed
pub enum FailReason { Chance }
```

- **Engine integration:**
  - **Active set.** `GameState.active: ActiveSet` replaces `PlayerFlags.ironman`, `onElderIsle`, `xpBoostExpiresAt`, `prestigeXpBoosts`,
    `activeBlessingKey/ExpiresAt`, `activePotionKey` and the church part of boost state. A save created at game start holds the chosen game
    mode (default `standard`) and the realm `mainland`. `Command::Travel` swaps the realm entry; it is refused with a reason while a session
    runs (rule of the base content, `Reason::Locked`).
  - **Policy.** `compile` builds, per active-set version, the ordered rule list (spheres first by kind then key, then effects by `since`),
    folding `extends`. `decide` returns the first denying rule as `Reason`, else allowed; allowed has no reason unless an explicit allow rule
    matched. Object access is `requires` met and no active source denies. Decisions are cached by `(action, table, key)` and dropped when
    `version` changes. Modifier filter: the action `ApplyModifier` is evaluated once per term when it is pushed into a stack, giving a
    `SourceMask` (bit i set when source i denies it); `resolve` skips a term with one AND `mask & active_mask != 0` and finds the sphere for
    the trace only for skipped terms. No per-tick work: everything is keyed on the version.
  - **Effects.** `Apply` of a new effect computes `lasts` once through the modifier stack (kind `EffectDuration`, a proposed addition, scope `Global` as the existing
    `BlessingDuration`, which is its blessing case: base seconds plus Add terms for buildings and the monument, then the prestige Mul, exactly
    Android's `(24 h + extras) x mult`) and stores `Until::At(now + lasts)`; the duration is never recalculated. Same effect applied again:
    `Extend` adds to `until`, `Replace` sets `now + lasts`, `Stack` raises the count up to `stack_max`. `Grant::Effect`: `Extend(d)` on an
    inactive effect is an `Apply` with duration `d` (Android `grantXpBoostUnlocked`, `PlayerRepository.kt:1336`); `Refresh` resets to the
    full duration of the current tier; `Upgrade` swaps to `upgrades_to` keeping the remaining time. When an entry's `requires` is lost (the
    prestige of prayer), the engine swaps it for the strongest earlier tier of the chain that is still allowed, keeping `until`, else removes it
    with `LeftWhy::REQUIREMENT_LOST` (Android `PlayerRepository.kt:1455-1470`). A group member applied while another is active follows
    `group_conflict` (placeholder `block`, Open question 2).
  - **Expiry.** Each `Until::At` registers `Work::EffectEnd` in the scheduler of `core/game-clock`; `advance()` removes due entries at the
    cycle boundary, bumps `version` once and emits one `LeftActiveSet`. `next_wakeup()` already includes the earliest one, so the client sets
    one alarm instead of one per boost. `SessionEnd` entries leave when their session settles; `Charges(n)` decrement per use and leave at 0.
  - **Sessions.** A session captures `active.version` and the resolved stack at its start (like `level_at_start`); settlement uses that
    set. Offline segmented settlement (`core/game-clock`) cuts at set changes and uses each segment's set.
  - **Consumables and the pouch.** Items stay items; the `consumable` trait names the effect. Outside combat `Command::UseItem` rolls
    `fail_chance` (modifier `ApplyFailChance`, clamped 0..1; the roll and its entropy blend are `Rolls::chance` of `core/entropy`, callers never
    handle entropy), then applies the effect. In combat only potions in the equipped pouch are usable. The pouch is an item with the
    `container` trait in the new slot `EquipSlot::Pouch`; slots = `container.slots` + modifier `PouchSlots`. Contents persist in
    `Equipment.pouch`, order is use priority. While a combat session runs the pouch is read-only (decided; `decide(EditPouch)` returns
    `Reason::Locked(CombatSession)`; the lock is an engine rule, content cannot author it). The combat simulator gets a copy of the pouch and a
    local effect list at session start, so the whole session is still simulated at start; settlement removes the used potions. Proposed addition
    (Open question 4): the lock lasts until settlement, and potions leave the pouch at settlement, so a second session cannot count the same
    potions; the decision only makes the pouch read-only during combat. Failure: `EffectFailed { effect, reason }`, cost consumed, then
    `on_fail`: an optional fixed `grants` list and/or an optional weighted table of grant lists (picked with `Rolls::pick`, so entropy and luck
    intervention apply; the table may set `luck_intervention: false` and `exclusive` groups per `core/entropy`). Default: nothing.
  - **Views.** `ActiveSetView`, `DecisionView`, the `modifierBreakdown` trace (`skipped: Sphere(id)`), pouch contents in the equipment view.
  - **Events.** `EnteredActiveSet`, `LeftActiveSet`, `EffectFailed`.
- **Order of work (Phase 3, see ADR 0007):** (1) the types and the `ActiveSet` with spheres only, `Policy::compile` and `decide`, the modifier
  filter bitmask and the removal of `Origin`/`on_elder_isle` from the stack, on a manual clock (needs only `GameTime`); (2) effects with
  constant durations, `Work::EffectEnd` once the scheduler of [`core/game-clock`](game-clock.md) exists, `Grant::Effect` as an `ActiveSet`
  method; (3) consumables, the pouch and `fail_chance` once `Rolls` of [`core/entropy`](entropy.md) exists; (4) content tables, base spheres
  and the importer. Engine commands, views and events are Phase 5.
- **Content:**
  - `spheres.json` (new) and `effects.json` (new); `blessings.json` folds into effects (27 entries, magnitudes become `modifiers`, the XP
    type to `xp` Mul, COINS to `coins`, DEFENSE to `combat_stat` Add on `defense_bonus`; the unit mapping is to be checked against
    `blessings.json:2-31` and is `unverified` until wired). `recipes/herblore.json` keeps `effects` as legacy input; at load each potion gets a
    `consumable` trait and an effect `Session`-lasting with flat `combat_stat` modifiers, the `enhanced_*` variants are generated as today.
  - Base content ships spheres `standard`, `ironman`, `mainland`, `elder_isle` (sketch):

```json
{ "standard":   { "kind": "game_mode", "activation": "chosen_at_start", "doc": "Default rules.", "traits": { "offline_settlement": { "strategy": "segmented" } } },
  "ironman":    { "kind": "game_mode", "activation": "chosen_at_start", "extends": ["standard"], "doc": "No purchased or gifted boosts.",
    "rules": [
      { "effect": "deny", "action": "apply_modifier", "selector": { "tags": ["ironman_inert"] } },
      { "effect": "deny", "action": "apply_modifier", "selector": { "table": "pets", "except": { "keys": ["aether_hatchling"] } } },
      { "effect": "deny", "action": "apply_effect",  "selector": { "tags": ["ironman_inert"] } },
      { "effect": "deny", "action": "buy",           "selector": { "table": "shops" } },
      { "effect": "deny", "action": "hire",          "selector": { "table": "inn" } },
      { "effect": "deny", "action": "change_race",   "selector": {} } ],
    "traits": { "race_locked": {}, "prestige_cap_own_race": {} } },
  "mainland":   { "kind": "realm", "group": "realm", "activation": { "travel": {} }, "doc": "The mainland." },
  "elder_isle": { "kind": "realm", "group": "realm", "activation": { "travel": { "requires": { "flag": "elder_isle_unlocked" } } },
    "rules": [ { "effect": "deny", "action": "apply_modifier", "selector": { "tags": ["mainland_only"] } } ],
    "traits": { "separate_skill_pool": { "pool": "elder" } }, "doc": "Walled-off realm with its own skill pool." } }
```

  Tags `ironman_inert` sit on the purchased boost, the XP and coin blessings, caps, the tower bonus; `mainland_only` on whatever the Isle
  option (Open questions 1) selects. Shipped effects (sketch): `xp_boost_2x` (`lasts` 48 h, `refresh` extend, tags `ironman_inert`, source
  class `boost_2x`), `post_prestige_boost` (48 h, `replace`, `param` = skill), the blessing tiers (group `blessing`, `upgrades_to` chain,
  `requires` prayer level) and potion effects.
  - Schema deltas against Android: `blessings.json` fields move; new tags; sigil `on_elder_isle` gives way to the tag `mainland_only`.
    New validator rules (ids continue after V59 of `core/entropy`): **V60** error: sphere `extends` is cyclic; **V61** error: no realm
    member is entered at creation, or more than one; **V62** error: a `Selector` key is not in its table; **V63** error: effect `lasts` is not
    positive; **V64** error: `upgrades_to` is cyclic or leaves the group; **V65** error: `stack_max < 1` with `Stack`, or set without it;
    **V66** error: a policy `Action` with a selector kind that does not fit it (for example `sources` on `Buy`). The required `doc` of every
    sphere and effect is the rule V55 of [`core/content-reference`](content-reference.md) (its list of tables gains `spheres` and `effects`).
- **Determinism & time:** no wall clock: all instants are `GameTime` ticks, durations are game seconds (`GameSpan`) converted once with the
  save's `ticks_per_game_second` (`core/game-clock`); effect ends happen at cycle boundaries, never early. The only randomness is `fail_chance`
  and the failure table, drawn from the session or command stream of the seeded `Rng` (`core/entropy`); the policy and the stack are
  deterministic and RNG-free. Insertion order of active entries does not change results (rules compile in a fixed order).
- **Text:** keys only: `sphere_<key>_name`, `effect_<key>_name`, `policy_reason_<sphere>_<rule index>` (derived by the client from the
  `ReasonView`; `doc` is author-facing English, not shown), `lock_combat_session`. Blessing and boost labels keep today's strings.
- **Persistence:** `GameState.active: ActiveSet` (entries with since, until, param); `Equipment.pouch`; removed fields as listed under
  Data migration. `Until::At` is stored as game ticks. Importing Android saves needs the conversion above.
- **Deviations:**
  1. **Session-start snapshot instead of collect-time evaluation.** Reason: expiry no longer depends on when the player taps Collect; a
     session is reproducible from its start (offline settlement, `level_at_start` precedent). Cost: see Behaviour change 1.
  2. **One policy replaces ~40 `if (flags.ironman)` and Isle guards**, and prediction equals payout. `predictionXpMult` and
     `blessingXpPercent` disappear.
  3. **Whitelist by omission becomes explicit rules and tags** on the Isle (Android) versus the SDK's current gear/tool terms applying there.
  4. **Removed** `Origin`, per-term `on_elder_isle`, `ModifierContext.ironman/on_elder_isle`, the check at
     `crates/if-core/src/modifiers/stack.rs:200`, the ironman branch of `attribution.rs:68` (`blessing_xp_percent` asks the policy),
     `ironman_allowed` and `Realm` in `core/currencies` (D36), and the sigil `on_elder_isle` (D25, a tag now).
  5. **Blessing conflict.** Android refuses a different blessing while one runs (`AlreadyActive`) and extends only the same one; the decision
     text assumed a different member replaces the active one. Unresolved: Open question 2. `group_conflict` is a proposed addition.
  6. **Potions.** The pouch with several slots, `auto_use` and `fail_chance` are decided and new. Removing potions at settlement instead of at
     the start is a proposed addition (Open question 4).
  7. **Provisional ranks** of `ModifierSource::Sphere` and `Effect` (and the three kept classes) stay provisional (`core/modifiers`).
  8. **Proposed additions, authors decide:** the closed action list beyond the decided examples; selector `except` and `kinds`; the leaf
     `EffectActive`; `modifier_source`; the kind `EffectDuration`; the name `SphereActivation` and `CalendarWindow`; effect `requires` with
     downgrade; `EffectRef::ActiveInGroup`. All are listed in Open question 9; none is a decision.
- **Alternatives:**
  - **Keep booleans** (`ironman`, `on_elder_isle`) in a context struct: smallest step, rejected (the decided sphere model).
  - **Policy with allow-overrides / default deny:** gives allow-lists (Isle as a whitelist) but makes every new source need a rule;
    deny-overrides with default allow was decided. A sphere may later declare `default: deny`.
  - **Effects as spheres:** one concept, but spheres are the player's situation and effects have time, groups and charges (decided split).
  - **Per-effect alarms kept in the client:** rejected; `next_wakeup()` covers them.
- **Parity tests (new behaviour; the Android tests below are the reference):**
  - Ironman matrix: for 1 000 seeded player states, `BoostRepository.xpMultiplier` equals the SDK `Xp` stack for ironman on/off (boost, blessing type
    XP/DEFENSE/COINS, post-prestige boost, prestige tier), with the DEFENSE blessing still applied and the Aether pet still boosting.
  - Isle: with the chosen option, the skipped and applied lists of the Isle table above are asserted term by term; `SkipReason::Sphere(elder_isle)`.
  - Policy: deny overrides allow; a nested `except`; every decision carries sphere and rule; the bitmask result equals a naive per-term evaluation
    (property test over random active sets and terms); the cache is invalidated by exactly one version bump per change batch.
  - Effects: Apply/Extend/Refresh/Upgrade (remaining time kept on upgrade, reset on refresh); group `block` and `replace`; a prayer prestige
    downgrade keeps `until`; expiry at the first cycle boundary at or after `until`, never before; 7 days of effects with work cost O(entries) per cycle.
  - Duration: the blessing duration through the stack equals `(24 h + extras + 6 h) x (1 + pct)` for Android's building and monument cases.
  - Consumables: pouch order is use priority; read-only during a session (`Locked`); settlement removes exactly the used potions; `fail_chance`
    0.3 over 10 000 draws within a binomial band; failure table with an exclusive group; `EffectFailed` emitted.
  - Existing Android tests that should pass unchanged against the SDK-backed wrapper (they call internal helpers that become thin wrappers):
    `repository/ElderXpPredictionTest.kt:21-37`, `ui/viewmodel/PreviewXpVsHomeTest.kt:37-54`, `ui/viewmodel/BonusAttributionTest.kt:52-57`,
    `ui/viewmodel/IsleChurchCollectTest.kt:15-52`, `repository/IsleXpDisplayTest.kt:72-106`, `repository/IsleQueueGuardsTest.kt:16-34`,
    `ui/viewmodel/SapphireXpMainlandTest.kt:27-73`, `simulator/PetBattleTest.kt:351-352`, `repository/IsleQueueEndTimeTest.kt`,
    `ui/viewmodel/IsleDirectCombatDurationTest.kt`. `repository/SessionClockTrustTest.kt` belongs to `core/game-clock`. Tests of
    Deviation 1 (collect-time evaluation) are not expected to pass and are replaced by the session-start tests above.

## Open questions

1. **Which Elder Isle rule?** (authors decide.) Android's Isle applies the elder pool, elder level and Sapphire XP scaling, isle sigils and
   elder Agility session length, and skips 2x boost, post-prestige boost, blessings, Goose, caps, heirlooms, prestige xp/yield/flow, tool
   efficiency, gem chance, pet boost and drops, mainland agility/floor/town duration and the quest hooks (table in Origin). Options:
   **A** (faithful): the Isle denies `apply_modifier` for those sources and kinds, gear and combat terms keep applying; **B** (tag-driven):
   content tags what is `mainland_only` and the Isle denies the tag, untagged terms apply (moddable, includes the new gear terms); **C** (simple):
   the Isle denies every source except gear and sigils. A is closest to Android; B costs content tagging. Also open: the combat rows marked
   `unverified` (gear, prestige combat bonus, pets are not gated in combat today).
2. **Blessing conflict: block or replace?** (research finding, authors decide.) Android never replaces an active blessing with a different
   one: `ChurchRepository.activateBlessing` refuses with `AlreadyActive` and only extends the same blessing (`ChurchRepository.kt:108-157`,
   refusal `:110-111`, extension `:144-145`). The decision text of 2026-12-08 ("one active per group", `refresh` extend/replace/stack) assumed
   that applying a different member replaces the active one. The two disagree. `group_conflict` (`block` | `replace`) is a proposed addition
   that can express both; until the authors choose, the sketches and parity tests use `block` (= Android) as a placeholder, not as a
   decision. With `replace` a player can switch blessings and the remaining time of the old one is lost unless the switch is an `Upgrade`.
3. **Allow rules** never change an outcome while default is allow and deny wins; keep them for traces and a later default-deny sphere, or drop?
4. **Pouch lock until settlement** (proposed addition; decided is read-only during combat) and potion removal at settlement instead of at
   start, to prevent counting a potion twice; also the lock as an engine reason rather than content: confirm.
5. **Save signature demotion** of tampered imported ironman saves (`PlayerRepository.kt:1916-1950`, key is public): keep in the Android wrapper,
   move into `import_android_export`, or drop.
6. **`auto_use` needs combat-state Requirement leaves** (health percentage); none exist. Until then `auto_use` is `None` (use at the start in
   pouch order, as Android).
7. **Dependencies and interim.** `variables.json` / `curves.json` (`core/modifier-activation`), `Grant` (`core/currencies`), `GameTime`,
   `ContentDuration` and the scheduler ([`core/game-clock`](game-clock.md)), `Rng`/`Chance`/`Rolls` ([`core/entropy`](entropy.md)) are unbuilt. Phase 3 can start with: `ActiveSet` and `Policy` without
   effects durations (spheres only), effect durations as constants behind the future variable names, `GameTime(u64)` driven by a manual clock,
   `Grant::Effect` as a plain `ActiveSet` method, `fail_chance` as an `f64` converted at the scale default 10 000.
8. **Documents outside `proposals/` that should change:** `domains/glossary.md` Ironman entry (it names blessings, the Goose pet and
   capes; Android keeps DEFENSE blessings and the Aether Hatchling and also blocks all other pets, buying, workers and the tower bonus);
   `core/modifiers.md` source list (Effect and Sphere sources, `SkipReason`, the kinds `EffectDuration`, `ApplyFailChance`, `PouchSlots`),
   `core/currencies.md` (D36 text, `Grant::Effect` payload), `core/sockets-and-sigils.md` (D25 tag name), `docs/sdk/state-model.md`
   (`Equipment.pouch`), `docs/sdk/engine-api.md` (commands, events, views above).
9. **Proposed additions, authors decide.** The decisions of 2026-12-08 do not contain these; this proposal adds them and tags each where it
   appears. Keep, change or drop each: (a) selector `except` ("all pets but one") and selector `kinds`; (b) the Requirement leaf `EffectActive`
   ("boost already running"); (c) actions beyond the decided examples: `apply_effect`, `travel`, `unequip`, `use_item`, `edit_pouch`, `hire`,
   `change_race`; (d) `group_conflict` (question 2); (e) `modifier_source` on effects, which keeps the 2026-12-06 trace order of
   `core/modifiers`; (f) the modifier kind `EffectDuration` (decided: the duration is resolved at entry; the stack is this proposal's way
   of doing it, `BlessingDuration` is its blessing case); (g) the type name `SphereActivation` (the four kinds are decided) and the fields
   of `CalendarWindow`, which nothing else defines; (h) effect `requires` with a downgrade along the `upgrades_to` chain (Android's prayer
   prestige downgrade); (i) `EffectRef::ActiveInGroup` (the monument touch); (j) pouch lock and potion removal at settlement (question 4);
   (k) effects carry rules (decided) but the decided `SkipReason::Sphere(SphereId)` cannot name an effect that denies a term, and the policy
   `Reason` already uses `ActiveSourceId`: widen `SkipReason` the same way or forbid `apply_modifier` rules on effects.

## Decision log

- `2026-12-08` — written and accepted: decided by the authors while grilling the Phase 0-2 open questions (desktop docs/sdk/todo/phase-*.md). Open
  items above are research findings or details the decisions did not cover; the Elder Isle rule (question 1) is left to the authors.
- `2026-12-09` — consistency pass against `core/game-clock` and `core/entropy`: `SkipReason` restored to the decided `Sphere(SphereId)`;
  the blessing conflict default withdrawn from the text and recorded as a research finding (question 2); every mechanism beyond the decisions
  tagged and listed once (question 9); `Lasts` uses the `ContentDuration` of `core/game-clock`; `EffectDuration` scope is `Global`
  (`ModifierScope` has no group scope); validator ids V60-V66 assigned after V59 of `core/entropy`; order of work added; the data migration
  of stamps defers to `core/game-clock`.
- `2026-12-09` — authors' answers (decision value unchanged): the number of blessings active at once is a variable, default 1, replacing
  the yes/no `group_conflict` (block or replace at the limit is still open). The Elder Isle rule is data: the realm sphere declares what it
  forbids through parameters with wildcards, for example `forbid: { blessings: "*", ... }`, with exceptions, so the selector additions
  `except` and `kinds` are kept. Syntax, wildcard range and the full Isle list are open. Tracked in the desktop `docs/sdk/open-decisions.md`.
