# Proposal: Inventory and equipment

- **Decision:** open
- **Fidelity:** adapted
- **Reference:** IdleFantasy-android @ `acb5e303`

## Origin

- **Source:** Kotlin paths relative to `app/src/main/kotlin/com/fantasyidler/`:
  `data/model/Player.kt:27-33`, `data/model/PlayerModels.kt:721-775` (`EquipSlot`), `data/json/EquipmentData.kt:6-40`,
  `repository/PlayerRepository.kt` (`grantItems` 245-251, `consumeItems` 521-537, add/grant 606-618 and 2165-2196,
  `updateEquipped` 1017-1023, `applyLoadout` 1033-1084, buy/sell 1092-1184, prestige re-validation 1348-1423),
  `ui/viewmodel/InventoryViewModel.kt:160-199,328-558`, `ui/viewmodel/ShopViewModel.kt:724-767`,
  `repository/FoodReservation.kt:29-99`; data `app/src/main/assets/data/equipment.json`.
- **Kind:** data model, repository logic and ViewModel logic.
- **Purpose:** what the player owns, what is worn or held, and which items may be worn.
- **Behaviour:**

  **Inventory**
  1. `Map<String, Int>`, item key -> quantity, stored as JSON.
  2. **No capacity**: no slot count, no weight, no limit on distinct items.
  3. **No stack limit** besides `Int`. `grantItem`, `addItem`, `addItems` and treasure gems saturate at
     `Int.MAX_VALUE` (`:566,612,2172,2189`). `buyItem` (`:1097`), `grantItems` (`:249`), claim grants (`:2115,2154`),
     arena loot (`:1598`) and crafting output use unchecked `+`.
  4. **Heirlooms are unique** only in `grantItems` (set to 1 when granted, `:246-251`); other grant paths add normally.
  5. Entries are removed when the quantity reaches 0 (`:532-533`). Granting 0 can leave a zero entry.
  6. `consumeItems` is all-or-nothing and returns `false` when anything is short (`:527-534`). Negative quantities are
     rejected there and in `grantItem`/`addItems`, not in `sellItem`/`buyItem`.
  7. **Equipped items stay in the inventory**; equipping moves nothing. `equipped` is only a reference.
  8. Selling the last copy unequips it (`:1134-1136,1166-1168`). Other removal paths (`consumeItems`, bone burying) do
     not.
  9. `sellItem(protectEquipped = true)` refuses to go below the equipped count, or 1 if any style loadout remembers the
     item (`:1122-1130`). Story keepsakes (`MainStory.KEEPSAKES`) cannot be sold (`:1120,1160`).
  10. `seenItemKeys` records items ever obtained (`plusSeen`, `:46-47`); not every grant path calls it (treasure gems
      do not). `lockedItems` blocks selling, but only in `ShopViewModel` (`:372,403,457,494,560`), not in the repository.
  11. Food is reserved: spendable food = inventory minus food simulated in uncollected sessions
      (`FoodReservation.kt:49-87`).

  **Equipment**
  12. `Map<String, String?>`, 22 positions: `weapon_atk`, `weapon_str`, `weapon_ranged`, `weapon_magic`; `head`, `body`,
      `legs`, `boots`, `cape`, `ring`, `necklace`, `shield`, `signet`; `pickaxe`, `axe`, `fishing_rod`, `hoe`,
      `hammer`, `tinderbox`, `grappling_hook`, `frying_pan`, `lockpick` (`PlayerModels.kt:725-765`). The legacy
      `weapon` key is moved to the style slot of the item's `combat_style`, default attack
      (`InventoryViewModel.kt:185-199`, duplicated at `CombatViewModel.kt:481-495`).
  13. **Slot compatibility** is enforced only by the picker: a weapon position takes items with `slot == "weapon"` and
      the matching `combat_style`; every other position takes `slot == position` (`InventoryViewModel.kt:161-177`).
      `equip()` itself checks neither slot nor ownership; `updateEquipped` checks nothing.
  14. **Requirements** are `Map<skill, level>`, all must hold, against mainland levels, a missing skill counting 1
      (`:333`). An unknown item has no requirements. Heirlooms in `equipment.json` have `{}`.
  15. **Two-handed and shield** (`:343-364`): equipping a `two_handed` weapon into any weapon position clears `shield`.
      Equipping a shield clears the **active** weapon position if its weapon is two-handed; other styles keep theirs.
  16. **Active weapon position** = `activeWeaponSlot`, else the first filled one in atk/str/ranged/magic order, else atk.
  17. **Per-style armour loadouts** (`armorLoadouts[style][slot]`, key absent = leave alone, null = empty): any change
      of an armour slot (the 9 from `head` to `signet`) records a full armour snapshot under the active style
      (`:395-405`). `applyLoadout(style)` first clears the shield if the style's weapon is two-handed, then restores
      each recorded slot if the item is still owned and its requirements are met (otherwise leaves the slot), stores the
      result as the style's loadout, and restores the remembered arrow (ranged, if owned) or spell (magic)
      (`PlayerRepository.kt:1033-1084`).
  18. **Equip best** (`:407-558`) chooses per position by a style-weighted score (heirlooms at current stats), keeps the
      current item on a tie, respects the two-handed rule, and rewrites the other styles' loadouts.
  19. **Prestige re-validation** (`PlayerRepository.kt:1398-1423`): each position whose item no longer meets its
      requirements gets the owned valid item with the highest `attack + strength + defense`; else a bronze starter item
      (`:1349-1363`), which is **added** to the inventory; else it is emptied. This path ignores the two-handed rule.
  20. The `signet` position is hidden until `ancient_signet` is in `seenItemKeys` (`ui/screen/CombatScreen.kt:702`).
  21. Food, arrows, runes and spell are **not** equipment positions; they are `PlayerFlags` fields.
  22. **Sell old gear** (`ShopViewModel.kt:733-767`) keeps equipped, loadout, queued and reserved copies, skill capes and
      optionally one keeper.
  23. A new character owns and wears `bronze_pickaxe`, `bronze_axe`, `bronze_fishing_rod`, `bronze_boots`
      (`PlayerRepository.kt:2226-2238`).
- **Inputs / data:** `equipment.json` (`slot`, `combat_style`, `requirements`, `two_handed`, `heirloom_skill`,
  `cape_skill`, bonuses).
- **State & side effects:** `players.inventory`, `players.equipped`, flags `seenItemKeys`, `lockedItems`,
  `armorLoadouts`, loadout arrow/spell, `activeWeaponSlot`; hidden-achievement counters on sales.
- **Callers:** equip/unequip/equip best: `InventoryViewModel`. `applyLoadout`: `CombatViewModel.kt:519`,
  `SlayerViewModel.kt:422`, `TowerViewModel.kt:437`. `prestigeSkill`: `PrestigeViewModel.kt:166`,
  `SkillsViewModel.kt:1114`, `CombatViewModel.kt:1156`. `buyItem`: `ShopViewModel.kt:639`, `InnViewModel.kt:122`.
  `sellItem`/`sellItemsBulk`: `ShopViewModel.kt:473,641`, debug `InventoryViewModel.kt:792,811`. Treasures:
  `InventoryViewModel.kt:315`. Bones: `BoneAltarViewModel.kt:211`. `toggleItemLock`: `ShopViewModel.kt:426`.
  `migrateSeenItems`: `profile/ArmoryViewModel.kt:65`. `migratePetsFromInventory`: `HomeViewModel.kt:360`. Reads:
  `QueuedSessionStarter`, `WorkerQueuedSessionStarter`, simulators' preview code and many ViewModels.
- **Platform coupling:** Room, `Mutex`, snackbar strings built in the ViewModel; the equip rules live in UI code.

## Proposal

- **Target:** `if-core`, `state/inventory.rs` and `state/equipment.rs`, errors in `state/error.rs` (see
  [player state](player-state.md)). Gear scoring ("equip best") goes to `combat/`.
- **Replaces:**
  - **Adoption step:** grants and consumption inside collect at step 3; equip, loadout, buy and sell commands at step 4
    (`docs/sdk/bindings.md`). Needed first: `equipment` content (exists), `GameState`, `import_android_export`.
  - **Removed from Android:** in `PlayerRepository.kt` the item operations and `updateEquipped`, `applyLoadout`,
    `prestigeStarterGearForSlot` and the re-validation loop; in `InventoryViewModel.kt` `equip`, `unequip`,
    `migrateWeaponSlots`, `recordArmorLoadoutChanges`, the scoring and equip-best functions (`:395-558`), and the
    duplicate migration in `CombatViewModel.kt:481-495`; the `EquipSlot` object becomes the generated `LoadoutSlot`;
    `equipment.json` moves to SDK content (content-types proposal).
  - **Stays in Android:** pickers, sorting, snackbar wording, item icons and names, the shop screens and previews, the
    debug sheets (via debug commands).
  - **Kotlin-facing surface:**

```kotlin
enum class LoadoutSlot { WEAPON_ATTACK, WEAPON_STRENGTH, WEAPON_RANGED, WEAPON_MAGIC, HEAD, BODY, LEGS, BOOTS, CAPE,
    RING, NECKLACE, SHIELD, SIGNET, PICKAXE, AXE, FISHING_ROD, HOE, HAMMER, TINDERBOX, GRAPPLING_HOOK, FRYING_PAN, LOCKPICK }
data class ItemStack(val item: String, val qty: Int, val locked: Boolean)
data class EquippedItem(val slot: LoadoutSlot, val item: String)
data class SlotCandidate(val item: String, val meetsRequirements: Boolean)
data class InventoryView(val stacks: List<ItemStack>, val equipped: List<EquippedItem>,
    val activeStyle: CombatStyle, val seen: List<String>)

class Engine {
    fun inventoryView(): InventoryView
    fun slotCandidates(slot: LoadoutSlot): List<SlotCandidate>
    fun execute(command: Command): List<Event>      // @Throws(CommandException::class)
}
sealed class Command {
    data class Equip(val slot: LoadoutSlot, val item: String) : Command()
    data class Unequip(val slot: LoadoutSlot) : Command()
    data class SelectCombatStyle(val style: CombatStyle) : Command()   // sets active style, applies its loadout
    data class EquipBest(val group: GearGroup) : Command()             // COMBAT or TOOLS
    data class SetItemLock(val item: String, val locked: Boolean) : Command()
}
sealed class Event {
    data class EquipmentChanged(val slot: LoadoutSlot, val item: String?, val cause: UnequipCause) : Event()
    data class ItemsChanged(val items: List<ItemStack>) : Event()
}
sealed class CommandException : Exception() {
    class UnknownItem(val item: String); class NotOwned(val item: String)
    class WrongSlot(val item: String, val slot: LoadoutSlot)
    class RequirementNotMet(val item: String, val unmet: List<UnmetRequirement>)
    class NotEnough(val what: String, val need: Long, val have: Long)
}
```

  Buy, sell, treasure opening and bone burying are commands of the shop and prayer units built on the operations below.
  - **Call-site changes:** `InventoryViewModel.equip/unequip` -> `Equip`/`Unequip` and map `CommandException` and
    `EquipmentChanged.cause` (two-handed notice, issue #2151) to strings. `equipBestGear/Tools` -> `EquipBest`.
    The three `applyLoadout` callers -> `SelectCombatStyle`. `prestigeSkill` callers need nothing: re-validation runs
    inside the prestige command. `slot picker` -> `slotCandidates`. `inventory`/`equipped` decoding -> `inventoryView()`.
    The two `migrateWeaponSlots`, `migrateSeenItems` and `migratePetsFromInventory` calls are deleted (importer).
  - **Behaviour change for players:** an item whose last copy is consumed leaves its slot instead of staying as a ghost;
    prestige can no longer produce a two-handed weapon with a shield; equal-score ties in re-validation and equip best
    may pick a different item; locked items are refused by every sell path.
  - **Data migration:** needs `import_android_export` (see *Persistence*).
- **Shape:**

```rust
// state/inventory.rs
pub const MAX_STACK: u32 = i32::MAX as u32;          // Android's only limit; keeps the FFI Int exact

pub struct Inventory {
    items: BTreeMap<ItemId, u32>,                    // never holds 0
    locked: BTreeSet<ItemId>,
    seen: BTreeSet<ItemId>,
}
impl Inventory {
    pub fn count(&self, item: &str) -> u32;
    pub fn stack_limit(content: &Content, item: &ItemId) -> u32;   // heirloom: 1, else MAX_STACK
    pub(crate) fn add(&mut self, content: &Content, item: &ItemId, qty: u32) -> Result<u32, StateError>; // amount stored, saturating
    pub(crate) fn remove_all(&mut self, cost: &[(ItemId, u32)]) -> Result<(), StateError>;              // atomic
}
// No capacity field: Android has none (see Deviations and Alternatives).

// state/equipment.rs
pub enum LoadoutSlot { WeaponAttack, WeaponStrength, WeaponRanged, WeaponMagic, Head, /* ... */ Lockpick } // 22
impl LoadoutSlot {
    pub fn item_slot(self) -> EquipSlot;             // if_content::EquipSlot; the four weapon positions -> Weapon
    pub fn style(self) -> Option<CombatStyle>;
}
pub struct Equipment {
    slots: BTreeMap<LoadoutSlot, ItemId>,
    active_style: Option<CombatStyle>,
    loadouts: BTreeMap<CombatStyle, Loadout>,
}
pub struct Loadout {
    armour: BTreeMap<LoadoutSlot, Option<ItemId>>,   // absent = leave alone, None = empty
    arrow: Option<ItemId>,                           // ranged
    spell: Option<Key>,                              // magic
}
impl Equipment {
    pub fn item(&self, slot: LoadoutSlot) -> Option<&ItemId>;
    pub fn active_style(&self) -> CombatStyle;       // rule 16
}

// operations on GameState (they span skills, inventory and equipment)
impl GameState {
    pub(crate) fn equip(&mut self, content: &Content, slot: LoadoutSlot, item: &ItemId) -> Result<Vec<SlotChange>, StateError>;
    pub(crate) fn unequip(&mut self, slot: LoadoutSlot) -> Result<Vec<SlotChange>, StateError>;
    pub(crate) fn apply_loadout(&mut self, content: &Content, style: CombatStyle) -> Result<Vec<SlotChange>, StateError>;
    pub(crate) fn revalidate_equipment(&mut self, content: &Content) -> Result<Vec<SlotChange>, StateError>;
    pub(crate) fn remove_items(&mut self, cost: &[(ItemId, u32)]) -> Result<Vec<SlotChange>, StateError>; // unequips what runs out
}

// added to StateError
pub enum StateError {
    NotOwned { item: ItemId },
    WrongSlot { item: ItemId, slot: LoadoutSlot },
    RequirementNotMet { item: ItemId, explanation: Explanation },
}
```

  `equip` checks, in order: item exists in content; owned; `data.slot == slot.item_slot()`; for a weapon position
  `data.combat_style == slot.style()`; `data.requires.evaluate(self)`. `if-content` already folds `requirements` into
  `requires` (`crates/if-content/src/legacy.rs`, the `EquipmentData` fold), so content and mods can add other gates.
  Then it applies rule 15 and records the loadout (rule 17).

  **Note on the planned shape:** `if_content::EquipSlot` is the *item kind* (19 values, one `Weapon`), not a position.
  `Equipment` cannot be keyed by it, because a character has four weapon positions. `LoadoutSlot` is needed.

- **Engine integration:** commands and events above; `inventory_view`, `slot_candidates`. `ItemsChanged` feeds quest and
  achievement hooks. Food reservation is computed from the session book, not stored in `Inventory`.
- **Content:** `equipment`; no schema change. The starter-gear table (rule 19) and the new-character kit (rule 23)
  should become content or variables.
- **Determinism & time:** none; `BTreeMap` order makes tie-breaks deterministic.
- **Text:** none from the SDK; errors carry keys and the requirement tree.
- **Persistence:** `inventory` (items, locked, seen) and `equipment` (slots, active style, loadouts). Android import:
  drop quantities <= 0; keep unknown item keys; move pet keys found in the inventory to pets; add the four starter keys
  and current items to `seen` (as `migrateSeenItems`, `PlayerRepository.kt:2200-2219`); drop null slots; migrate
  `weapon`; `active_weapon_slot` -> style; **clear** equipped keys that are not owned, and report it; do not otherwise
  re-check requirements or slot kinds on import (report only).
- **Deviations:**
  1. **Slot, ownership and requirement checks in the equip operation**, not in the picker. No visible change.
  2. **Equipped implies owned** after every removal path. Visible: ghost items disappear.
  3. **One saturating add with the heirloom limit** for all grant paths. Visible only at overflow, or where a non-session
     path would have stacked an heirloom.
  4. **Prestige re-validation respects two-handed/shield** (Android bug).
  5. **Ties break by item key**, not JSON insertion order.
  6. **Lock enforced by the sell operation**; debug removal uses a plain remove.
  7. **No capacity and no content stack limits**: the planned "stack limits, capacity" reduce to `MAX_STACK` and the
     heirloom limit. A capacity would be a new mechanic with no Android baseline.
  8. **Every grant marks `seen`.**
- **Alternatives:**
  - Per-item `max_stack` in content and an optional capacity (a bank) with `add` returning the overflow: needs a rule for
    overflowing loot from offline settlement; adopt only with a design for it.
  - Move items out of the inventory when equipped: cleaner ownership, but breaks loadouts that share one physical item
    and changes counts the player sees.
  - Keep requirement checks as `Map<skill, level>`: loses content gates.
- **Parity tests:**
  - Add `MAX_STACK` + 1 stores `MAX_STACK`; heirloom added twice counts 1; remove of the last copy deletes the entry.
  - `remove_all` with one short part changes nothing.
  - Equip with level one below a requirement fails and lists it; at the level succeeds. Strength weapon into the attack
    position: `WrongSlot`.
  - Two-handed into the ranged position with a shield worn: shield cleared. Shield with a two-handed active weapon:
    weapon cleared, an inactive style's two-handed weapon kept.
  - `apply_loadout` skips an item no longer owned or not wearable and keeps the current one; a `None` entry empties.
  - Selling or consuming 1 of 2 copies of a worn item keeps it worn; the last copy unequips.
  - Prestige with a two-handed fallback never leaves a shield.
  - Android tests: `ui/viewmodel/SellOldEquipmentTest.kt` (with the shop unit), `repository/FoodReservationTest.kt`,
    `repository/BacklogFoodReservationTest.kt`, `repository/SaveRoundTripTest.kt`. No Android test of `equip`,
    `applyLoadout` or equip best was found in `app/src/test` (by file name; contents not all read: unverified).

## Open questions

- Is `MAX_STACK = i32::MAX` right, or should items follow currencies D30 (type maximum, saturating FFI)?
- Do any recipes consume wearable items (deviation 2 would then empty a slot during crafting)? Not checked: unverified.
- Starter-gear table and new-character kit: content table or variables?
- Where are `ranged_loadout_arrow_key` and `magic_loadout_spell_name` recorded? Not traced: unverified.
- Heirloom XP: in `Inventory` (per item) or in the heirloom unit?
- Equip-best scoring: own proposal under `combat/`, or part of this one?
- `coins` as an inventory pseudo-item: `add` is expected to reject currency keys (currencies D29); confirm.
- Documents outside `proposals/` to change: `docs/design/state-model.md`.

## Decision log

- `2026-12-10` — open: proposal written against Android `acb5e303` (analysed by reading; no tests were run).
- `2026-12-10` — Phase 3 follows the plan where it is narrower than this proposal: `GameState` holds skills, inventory,
  equipment, coins (`u64`, until the currencies wallet), save stamps and the RNG state. Loadouts, item locks, seen items,
  the Elder Isle pool, flags and capes are not built. An inventory has an optional capacity (unset by default, as Android).
