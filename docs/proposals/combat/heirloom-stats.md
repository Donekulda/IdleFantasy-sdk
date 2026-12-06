# Proposal: HeirloomStats (heirloom item scaling)

- **Decision:** adapted (2026-12-06, see Decision log)
- **Fidelity:** adapted
- **Reference:** IdleFantasy-android @ `acb5e30`

## Origin

- **Source:** `app/src/main/kotlin/com/fantasyidler/simulator/HeirloomStats.kt:19-103`; tests
  `app/src/test/kotlin/com/fantasyidler/simulator/HeirloomStatsTest.kt:12-122`; data
  `app/src/main/assets/data/equipment.json` (14 heirloom items, `"heirloom_skill"` / `"heirloom_base"`, e.g. lines
  4584-4822) and the model `app/src/main/kotlin/com/fantasyidler/data/json/EquipmentData.kt` (fields `heirloomSkill`,
  `heirloomBase`; `HeirloomBase` with 7 stat ints defaulting to 0 and `efficiency` defaulting to 1.0f).
- **Kind:** function (pure `object`).
- **Purpose:** an heirloom item levels from 1 to 99 on its own XP (mirrored from the XP its wielder earns in the
  governing skill while it is equipped) and is weakened while the wielder's skill level is below 85. This
  unit turns the stored item XP and the wielder's level into the item's effective stats.
- **Behaviour:**
  1. Constants: `MAX_LEVEL = 99`, `GATE_LEVEL = 85`, `XP_CAP = XpTable.xpForLevel(99)` = 13,034,431
     (`HeirloomStats.kt:21-25`).
  2. `level(itemXp) = XpTable.levelForXp(min(itemXp, XP_CAP))` (`:27`).
  3. `scaleFraction(itemXp, skillLevel): Float` (`:30-34`), all `Float` arithmetic:
     `itemFraction = (level(itemXp) - 1) / 98f`; `gateFraction = min(max(skillLevel, 1), 85) / 85f`;
     result `itemFraction * gateFraction`.
  4. `slotForSkill(skill): String?` (`:37-55`) is a hard-coded `when`: mining -> `pickaxe`, woodcutting -> `axe`,
     fishing -> `fishing_rod`, farming -> `hoe`, smithing -> `hammer`, firemaking -> `tinderbox`, agility ->
     `grappling_hook`, cooking -> `frying_pan`, thieving -> `lockpick`, attack -> `weapon_atk`, strength -> `weapon_str`,
     ranged -> `weapon_ranged`, magic -> `weapon_magic`, hitpoints -> `ring` (the Midas Band), else `null`. These 14
     skills are exactly the 14 `heirloom_skill` values in `equipment.json`.
  5. `resolve(eq, itemXp, skillLevel)` (`:58-82`): non-heirloom (`heirloomSkill == null`) returns `eq` unchanged.
     Otherwise `base = eq.heirloomBase ?: HeirloomBase()`, `f = scaleFraction(...)`, and each scalable field is
     lerped between the item-level-1 value (`base`) and the item-level-99 value held in the equipment entry:
     - Integer stats: `lerp(b, m) = (b + (m - b) * f).roundToInt()` (`Int * Float` -> `Float`, `b + ...` in `Float`,
       Kotlin `roundToInt()` = round half up, `NaN -> 0`, saturating). Applied to `attackBonus`, `strengthBonus`,
       `defenseBonus` always; to `rangedAttackBonus`, `rangedStrengthBonus`, `magicAttackBonus`, `magicDamageBonus`
       only when the entry's value is non-null (`eq.x?.let { lerp(base.x, it) }`).
     - Efficiencies: `lerpF(b, m) = b + (m - b) * f` (`Float`) for the nine `*_efficiency` fields that are non-null,
       always starting from the single `base.efficiency` regardless of which tool field it is.
  6. `ownedHeirloomKeys(equipment, inventory)` (`:85-86`): inventory keys whose equipment entry has an `heirloomSkill`
     (used to stop a boss from rolling an owned heirloom again).
  7. `resolveAll(equipment, levels, heirloomXp)` (`:92-102`): if no entry is an heirloom return the same map;
     otherwise a copy of the whole map with each heirloom replaced by `resolve(eq, heirloomXp[key] ?: 0L, levels[skill] ?: 1)`.
  8. Item XP is written elsewhere: `PlayerRepository.mirrorHeirloomXp` adds the skill XP of the session to the equipped
     heirloom of that skill and caps at `XP_CAP` (`PlayerRepository.kt:190-211`); the mirror target is stamped at
     session start (`PlayerRepository.kt:218-237`, which calls `slotForSkill` at `:202,232`). Prestige resets the skill
     level but never `heirloomXp` (`PlayerModels.kt:34`), which is what makes the gate bite.
- **Inputs / data:** `GameDataRepository.equipment: Map<String, EquipmentData>`, `PlayerFlags.heirloomXp: Map<String,
  Long>` (`@SerialName("heirloom_xp")`, `PlayerModels.kt:35`), the wielder's skill levels.
  Item-level-99 stats are the plain fields of the equipment entry, item-level-1 stats are `heirloom_base`.
- **State & side effects:** none. Pure; callers read `flags.heirloomXp`.
- **Callers (resolve/resolveAll):** `QueuedSessionStarter.kt:509`, `WorkerQueuedSessionStarter.kt:81`,
  `CombatViewModel.kt:302,675,930,1206,1343`, `TowerViewModel.kt:197,300`, `SlayerViewModel.kt:169`,
  `DungeonPreviewXp.kt:52`, `InventoryViewModel.kt:158`, `ToolEfficiency.kt:32` (single item). `ownedHeirloomKeys`:
  `QueuedSessionStarter.kt:961`, `WorkerQueuedSessionStarter.kt:334`, `CombatViewModel.kt:1026,1408`. `level` (UI):
  `EquipmentComponents.kt:337`, `ArmoryTab.kt:242`. `slotForSkill`: `PlayerRepository.kt:202,232`. `XP_CAP`:
  `PlayerRepository.kt:208`, `GATE_LEVEL`: `ToolEfficiency.kt:61`.
- **Platform coupling:** none.

## Proposal

- **Target:** `if-core`, module `modifiers::heirloom` (`sdk/crates/if-core/src/modifiers/heirloom.rs`), per the user
  decision and the mapping table (`docs/sdk/crate-layout.md`). Depends on `skills::xp` and the `EquipmentData` /
  `HeirloomBase` types of `if-content` (`sdk/crates/if-content/src/schema/combat.rs:177-259`, already the same fields
  and defaults).
- **Replaces:**
  - **Adoption step:** step 1 (pure functions). Needs first: `skills::xp`; the SDK content copy (equipment table) for the
    bulk call; `if-ffi` exports below. The pure `resolve` works on `EquipmentData` records handed over by the wrapper
    before step 2.
  - **Removed from Android:** `HeirloomStats.kt:19-103` becomes a wrapper (`resolve`, `resolveAll`, `level`,
    `scaleFraction`, `ownedHeirloomKeys` delegate; all lerp code is deleted). `slotForSkill` (the `when` at `:37-55`) has
    **no SDK counterpart** (decided 2026-12-06, see Decision log): it stays in Kotlin only as long as
    `PlayerRepository` mirrors XP itself (until step 3) and is deleted with the mirror code then. `XP_CAP`, `MAX_LEVEL` and
    `GATE_LEVEL` keep their `val`/`const` names, backed by SDK constants.
  - **Stays in Android:** XP mirroring into `heirloomXp` (`PlayerRepository.mirrorHeirloomXp`, stamping at
    `:190-237`, including its `slotForSkill` calls at `:202,232`, until the settle/collect step 3), the heirloom level label in `EquipmentComponents.kt:337` and
    `ArmoryTab.kt:242` (formatting only, using the `level` wrapper), and the per-screen `equipMap` plumbing.
  - **Kotlin-facing surface:** a per-item pure call (keeps `HeirloomStatsTest` unchanged) and a coarse bulk call that
    returns **only the heirloom entries**, so `resolveAll` no longer copies or marshals the whole equipment table
    (hundreds of entries) over the boundary on every screen refresh.

```kotlin
// Generated by UniFFI (package uniffi.if_ffi)
fun heirloomLevel(itemXp: Long): Int
fun heirloomScaleFraction(itemXp: Long, skillLevel: Int): Float
fun heirloomResolve(eq: EquipmentData, itemXp: Long, skillLevel: Int): EquipmentData   // pure, test-friendly
fun heirloomXpCap(): Long
fun heirloomGateLevel(): Int                                                             // 85; UniFFI exports no const
// The item-level cap is the global MAX_LEVEL (xpTable().size, see skills/xp-table.md); there is no HEIRLOOM_MAX_LEVEL.
// Counts and levels cross as Kotlin Int/Long; unsigned Rust values saturate on conversion (decision 3).

class ContentHandle {
    fun heirloomOwnedKeys(inventoryKeys: Set<String>): Set<String>
    fun heirloomResolveAll(levels: Map<String, Int>, heirloomXp: Map<String, Long>): List<KeyedEquipment>  // heirlooms only
    // Step 3 only (mirroring moves into the engine); not needed while Android mirrors itself:
    // fun heirloomForSkill(equippedKeys: List<String>, skill: String, style: CombatStyle?): String?
}

// app wrapper (same API as today)
object HeirloomStats {
    fun resolveAll(equipment: Map<String, EquipmentData>, levels: Map<String, Int>, heirloomXp: Map<String, Long>) =
        equipment + handle.heirloomResolveAll(levels, heirloomXp).associate { it.key to it.value }
    // resolve, level, scaleFraction, ownedHeirloomKeys, XP_CAP: one-line delegates; slotForSkill stays Kotlin until step 3
}
```

  - **Call-site changes:** none for the 16 `resolveAll`/`ownedHeirloomKeys` callers listed above: they keep calling
    `HeirloomStats.*`. `ToolEfficiency.kt:32,61` is replaced as a whole (see `skills/tool-efficiency.md`).
    `InventoryViewModel.kt:158` passes its filtered `allEquipment`; the wrapper must merge by key, so a filtered map that
    omits an heirloom must not gain it (the merge keeps only keys present in the argument).
  - **Behaviour change for players:** none in the numbers for positive stats. Two consequences of the decisions below:
    (a) the credited heirloom is found by looking through the equipped items for one whose `heirloom_skill` equals the
    skill (weapons: also a matching `combat_style`) instead of a Kotlin slot `when`: if the shipped content ever gains an
    heirloom for a skill that `when` did not list, Android would ignore it and the SDK would not; with today's 14 items
    the result is identical. (b) `f32::round` replaces `roundToInt()`: they differ only on negative ties (`-2.5`), which
    no shipped heirloom produces (accepted, irrelevant).
  - **Data migration:** none. `heirloom_xp` and `heirloom_mirror_targets` (`PlayerModels.kt:35,38`) keep their shape
    (item key -> `Long`). The stored values are already capped at `XP_CAP`; the SDK caps again on read.
- **Shape:**

```rust
// if-content (EquipmentData additions, decided 2026-12-06)
pub struct EquipmentData {
    // ... existing fields (slot, requirements, attack_bonus, ..., heirloom_skill, heirloom_base) ...
    /// Generic gear boosts; the nine `*_efficiency` fields are folded in at load (see core/modifiers.md).
    pub modifiers: Vec<GearModifier>,
}
// The real `slot` vocabulary of sdk/content/equipment.json was read (2026-12-06): exactly 19 values --
// weapon, head, body, legs, boots, shield, necklace, ring, cape, signet, pickaxe, axe, fishing_rod, hoe, hammer,
// tinderbox, grappling_hook, frying_pan, lockpick -- the Android `EquipSlot` constants (PlayerModels.kt:733-759).
// It is CLOSED, so `slot` becomes the enum `EquipSlot` (strict parsing). It is the ONLY slot enum (decided 2026-12-06).
// Android's loadout positions (weapon_atk/_str/_ranged/_magic, PlayerModels.kt:727-730) are a state-model concern (where an
// item is worn), not content; there is no second enum and no `heirloom_slot` field.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EquipSlot { Weapon, Head, Body, Legs, Boots, Shield, Necklace, Ring, Cape, Signet, Pickaxe, Axe, FishingRod,
                     Hoe, Hammer, Tinderbox, GrapplingHook, FryingPan, Lockpick }
// GearModifier / ModifierValue: see core/modifiers.md. An heirloom entry carries `base` (item level 1) and `max` (item
// level 99) instead of `value`; everything else (kind, skill scope, op) is shared with ordinary gear boosts.

// if-core/src/modifiers/heirloom.rs
// No local MAX_LEVEL: the item-level cap is `crate::MAX_LEVEL` (single written cap, decision 1).
pub const GATE_LEVEL: u32 = 85;                                 // Rust constant in if-core (decision 7), not content
pub fn xp_cap() -> Xp;                                          // xp_for_level(Level::MAX)

pub fn level(item_xp: Xp) -> Level;                             // level_for_xp(min(item_xp, xp_cap()))
/// ((level-1)/(MAX_LEVEL-1) as f32) * (min(max(lvl,1),GATE_LEVEL)/GATE_LEVEL as f32): same op order as Kotlin, the
/// denominator 98f derived by `(MAX_LEVEL - 1) as f32`.
pub fn scale_fraction(item_xp: Xp, skill_level: u32) -> f32;

/// Effective stats of one heirloom; non-heirlooms are returned unchanged. With ONE factor f = item_fraction * gate_fraction:
/// - combat stat fields (attack_bonus, ...) stay plain fields: lerp(heirloom_base.x, x, f), `.round() as i32`
///   (stats are signed; the unsigned rule applies to levels, XP and counts);
/// - EVERY heirloom `GearModifier` (base/max pair) is lerped in f32 with the same f and returned as a plain `value` entry.
pub fn resolve(eq: &EquipmentData, item_xp: Xp, skill_level: u32) -> EquipmentData;

pub struct HeirloomInputs<'a> {
    pub levels: &'a BTreeMap<SkillId, u32>,        // wielder's current skill levels (missing = 1)
    pub heirloom_xp: &'a BTreeMap<ItemId, Xp>,     // missing = 0
}
/// ALL heirlooms in content (14 shipped), resolved with the defaults item XP 0 / skill level 1 where an input is
/// missing (as Android). Returns only these entries, not a copy of the equipment table (Android's `mapValues` rebuilds
/// the whole table); the caller overlays them.
pub fn resolve_all<'c>(equipment: &'c Table<EquipmentData>, inputs: HeirloomInputs<'_>)
    -> Vec<(&'c ItemId, EquipmentData)>;
pub fn owned_heirloom_keys<'c>(equipment: &'c Table<EquipmentData>, inventory: &BTreeMap<ItemId, u32>) -> BTreeSet<&'c ItemId>;

/// The equipped heirloom to credit with XP of `skill`: among the equipped items, the one whose `heirloom_skill == skill`;
/// for a weapon (`slot == Weapon`) its `combat_style` must additionally equal the fighting `style` (None = no weapon
/// credited). No slot table and no loadout-position enum: an item can only be worn in a position that fits it, so the
/// item's own data is enough. Replaces Android's `slotForSkill` (`HeirloomStats.kt:37-55`), which is redundant with the
/// `heirloomSkill == skill` check already made at `PlayerRepository.kt:204,231`.
pub fn heirloom_for_skill<'c>(equipped: impl IntoIterator<Item = (&'c ItemId, &'c EquipmentData)>,
                              skill: &SkillId, style: Option<CombatStyle>) -> Option<&'c ItemId>;
```

Session start (Phase 3, sessions proposal): the engine stamps the mirror targets once, the way Android does
(`PlayerRepository.stampHeirloomMirrorTargetsUnlocked`, `:224-237`): for every equipped heirloom, keep it when its weapon
matches the style that fights (Android's `weaponSlot` parameter, `:233`; here the fighting `CombatStyle`). Swapping gear
before collection cannot redirect the XP (issue #1632). Where the stamp lives is the sessions proposal's decision.

No `round_half_up` helper (decision 4): Rust `f32::round` (half away from zero) differs from Kotlin `roundToInt()` (half up)
only on negative ties, which are irrelevant for the shipped content and documented as an accepted deviation.

- **Engine integration:** `resolve_all` is called by the session planner and the combat loadout views to build the
  effective equipment before simulation (`QueuedSessionStarter.kt:509` and the ViewModel sites become one call inside
  `sessions::plan` / `combat::loadout`). `heirloom_for_skill`, `xp_cap` and `level` are used by settlement when XP is mirrored
  (`heirloom_xp[item] = min(heirloom_xp[item] + xp, xp_cap())`, `PlayerRepository.kt:208`). Views: `EquipmentView.heirloom
  { item_level, scale_fraction }` replaces the label code at `EquipmentComponents.kt:337` and `ArmoryTab.kt:242`. State read:
  `heirloom_xp`, skill levels, equipped items. No event.
- **Content:** `equipment.json` changes (decided 2026-12-06, revised the same day): **no new heirloom field.** The credited
  heirloom is found by the lookup rule of `heirloom_for_skill` (equipped item with `heirloom_skill == skill`; weapons also
  `combat_style == fighting style`). The earlier `heirloom_slot` field, the second slot enum `EquippedSlot` and the
  derived `ContentIndex.heirloom_slot_by_skill` are all dropped. `slot` becomes the closed enum `EquipSlot` (19 values
  read from the shipped file, see Shape), the only slot enum; loadout positions stay a state-model concern.
  Heirloom efficiency is carried by the generic `modifiers` list as a `base`/`max` pair (the legacy `*_efficiency` field and
  `heirloom_base.efficiency` are folded into one entry at load, `core/modifiers.md`).
  New validator rules (extending V08, `docs/proposals/core/content-types.md`): an item that carries `heirloom_base` or any
  `base`/`max` modifier **must have `heirloom_skill`** (an heirloom without it is an error), and `heirloom_skill` requires
  `heirloom_base`; an heirloom weapon (`slot = weapon`) has a `combat_style`; an heirloom tool has exactly one
  `tool_efficiency` modifier and it is a base/max pair; **warn (no failure)** when `heirloom_base` exceeds the maximum
  stats (a stat or a modifier `base` greater than its `max`), because the item would weaken as it levels (a mod may do it
  on purpose). There is no `heirloom_slot` rule; two items of one skill are legal (the player wears one per position).
- **Determinism & time:** no RNG, no clock. `f32` throughout, with the exact Android operation order
  (`f = item_fraction * gate_fraction`; `b + (m - b) * f`, where `(m - b)` is converted to `f32` first), so results are
  bit-identical to Kotlin on IEEE-754 hardware. Modifier values are stored as `f64` in content and converted to `f32` for the
  lerp (the stack composes in `f64` at the boundary, decision 13); a test asserts that `(x as f64) as f32 == x_text.parse::<f32>()`
  for every shipped base/max value, so the double conversion cannot change an operand. Rounding of the integer stats is
  `f32::round` (decision 4): Rust rounds half away from zero, Kotlin `roundToInt()` half up; they differ only for negative
  ties (`-2.5` -> Rust `-3`, Kotlin `-2`), which no shipped heirloom produces; the difference is documented, not worked
  around.
- **Text:** none (the level label is formatted by the client from `item_level`).
- **Persistence:** no new fields; reads `heirloom_xp` (item key -> XP). `heirloom_mirror_targets` is session state owned
  by the sessions proposal.
- **Deviations:**
  1. **No slot map: the heirloom is found by item data** (decided 2026-12-06, revises the earlier `heirloom_slot` decision).
     Android: a hard-coded `when` with 14 branches (`slotForSkill`) that is redundant with the `heirloomSkill == skill`
     check made right after it (`PlayerRepository.kt:204,231`). SDK: look through the equipped items for one with
     `heirloom_skill == skill`; weapons also need `combat_style` equal to the fighting style (Android's `weaponSlot`
     filter, `:233`). Reason: a new heirloom (or a mod) needs no code change and no extra field; no second enum. Cost: none
     in content (the Android JSON is unchanged); behaviour is identical for the 14 shipped items. If two equipped items
     carry the same `heirloom_skill` (only possible through mods), the lookup picks the one with the lower item key
     (deterministic; validator may warn on such content later).
  2. **`resolve_all` returns only heirloom entries** (all heirlooms in content, defaults item XP 0 and skill level 1, as
     Android) instead of a full copy of the map (decided). Reason: Android's `mapValues` rebuilds the whole equipment table;
     the boundary and the per-refresh allocation; the Kotlin wrapper overlays them, so the call sites see the same map.
  3. **Typed inputs** (`u32` levels, `u64` XP, typed ids) and a `HeirloomInputs` struct; level 0 behaves as 1 (the
     Kotlin `coerceAtLeast(1)`). The FFI converts from Kotlin `Int`/`Long` and saturates (decision 3). Stat fields stay
     signed (`i32`): content may carry negative stats.
  4. **`f32::round` instead of `roundToInt()`** (decided; the earlier `round_half_up` helper is dropped). Differs only on
     negative ties; accepted and irrelevant.
  5. **One cap, one gate** (decided). The item-level cap derives from the global `MAX_LEVEL` (the `98f` denominator is
     `(MAX_LEVEL - 1) as f32`); `GATE_LEVEL = 85` is an `if-core` constant, not content.
  6. **Heirloom efficiency is a `GearModifier` base/max pair** (decided, decision 12) instead of the nine `*_efficiency`
     fields plus the single `HeirloomBase.efficiency`; resolve lerps every entry with the same
     `item_fraction * gate_fraction` factor. Combat stat fields stay plain fields. Numbers are identical for the shipped
     heirlooms because each has exactly one efficiency field starting at `base.efficiency`.
  7. **Validator warns when `heirloom_base` exceeds the maximum stats** (decided); Android has no such check.
- **Alternatives:**
  - Keep the hard-coded `when` as a `for_heirloom_skill` function: exact Android, but a second place to edit when an
    heirloom is added. **Rejected** (decided).
  - Derive the slot from content with a `heirloom_slot_by_skill` index and the inverse weapon-style mapping (first draft):
    **rejected** (decided).
  - An explicit `heirloom_slot` content field with a second closed enum `EquippedSlot` (decision 8 of the first answers,
    2026-12-06): **rejected the same day** (superseded by the lookup rule); it duplicated what `heirloom_skill`,
    `slot` and `combat_style` already say.
  - Return a full map copy from `resolve_all` as Android's `mapValues` does: **rejected** (decided).
  - Cache the item level in state instead of recomputing `level(item_xp)` (a 99-entry binary search is already
    negligible); not worth a second source of truth.
  - Do the lerp in `f64`: simpler, but breaks bit parity with the saved Android behaviour at exact `.5` boundaries.
- **Parity tests:** (`blade` = `heirloom_blade`: attack 9..128, strength 12..143; `pickaxe` = `heirloom_pickaxe`:
  mining efficiency 1.25..5.25; `maxXp = 13_034_431`)
  - From `HeirloomStatsTest.kt`: `resolve(blade, 0, 85)` -> attack 9, strength 12 (`:37-41`); `resolve(blade, maxXp, 85)` -> 128
    and 143 (`:44-48`); `resolve(blade, maxXp, 1)` -> attack within `9..=12` (`:51-55`); level 85 and 99 give identical
    stats (`:58-63`); `level(u64::MAX) = 99` and `resolve(blade, u64::MAX, 85) == resolve(blade, maxXp, 85)` (`:66-71`);
    pickaxe at XP 0 -> `1.25`, at `maxXp` -> `5.25` (tolerance `0.001`), at `xp_for_level(50)` strictly between
    (`:74-79`); a non-heirloom passes through equal (`:82-85`); `resolve_all` replaces only heirlooms
    (`iron_scimitar` stays 9, `heirloom_blade` becomes 128 for attack level 85 and `maxXp`, `:88-97`);
    `owned_heirloom_keys` returns `{heirloom_blade}` (`:113-121`). The `slotForSkill` test (`:100-110`: mining, farming,
    attack, strength, ranged, magic map; defense, prayer, fletching give `null`) has no SDK function to run against; it is
    re-expressed as `heirloom_for_skill` cases below and the Kotlin `slotForSkill` test stays with the Kotlin `when` until step 3.
  - Hand-derived (to be confirmed by a Kotlin run): `blade` at `xp_for_level(50) = 101_333`, skill 85: item level 50 ->
    `f = 49/98 * 1 = 0.5` -> attack `9 + 119 * 0.5 = 68.5` -> **69**, strength `12 + 131 * 0.5 = 77.5` -> **78** (half up);
    `blade` at `maxXp`, skill 1: `f = 1/85` -> attack **10**, strength **14**; `pickaxe` at level-50 XP, skill 85 -> `3.25`;
    `scale_fraction(0, 85) = 0.0`, `scale_fraction(maxXp, 85) = 1.0`, `scale_fraction(maxXp, 0) = scale_fraction(maxXp, 1)`.
  - Midas Band (`midas_band`, `heirloom_skill = hitpoints`, bases 6/7/5/7/2/7/2, maxima 20/22/16/20/8/20/8) at `maxXp`,
    skill level 40: `f = 40/85`; ranged attack, magic attack and damage resolve from the non-null fields only; fields that
    are `null` in the entry stay `None` (efficiency fields likewise).
  - Rounding (decision 4, no `round_half_up` helper): positive ties agree with Kotlin (`68.5 -> 69`, `77.5 -> 78`,
    `2.5 -> 3`); `0.49999997 -> 0`; `NaN as i32 -> 0` and saturation at `i32::MAX`/`MIN` are the Rust `as` behaviour. The
    negative-tie difference (`-2.5`: Rust `-3`, Kotlin `-2`) is asserted as a documented deviation, not a failure.
  - Lookup rule (`heirloom_for_skill`): for each of the 14 heirlooms equipped alone, the lookup for its `heirloom_skill`
    returns that item and agrees with the Android `when` position for all 14 skills (`mining -> pickaxe`, ..., `attack ->
    weapon_atk`, ..., `hitpoints -> ring`; the table is a test fixture, not code); the other nine skills find nothing;
    an equipped heirloom of another skill is never credited; a weapon heirloom with `combat_style = melee_strength` is not
    found for `attack` XP when the fighting style is another one, and is found when it matches (Android's `weaponSlot`
    filter, `PlayerRepository.kt:233`; use the real style names of the content); an unequipped heirloom is never found.
    The `slot` vocabulary of `sdk/content/equipment.json` parses as `EquipSlot` (19 values); no `heirloom_slot` key exists
    and an unknown key is ignored (ADR 0002).
  - Modifiers (decision 12): the folded heirloom efficiency entry of `heirloom_pickaxe` has `base 1.25`, `max 5.25`; a
    synthetic heirloom with two base/max modifiers (`tool_efficiency` mining and `xp` global) resolves both with the same
    `f` as the combat stats of the same item (`f = 0.5` -> midpoints); non-heirloom modifiers are untouched.
  - Validator: an heirloom with `heirloom_base.attack_bonus > attack_bonus` produces a warning, not an error; a modifier with
    only `base` or only `max` is an error (decision 15); an item with `heirloom_base` or a base/max modifier but no
    `heirloom_skill` is an error; an heirloom weapon without `combat_style` is an error.
  - `resolve_all` returns exactly the 14 heirloom keys for the shipped content, with XP 0 and skill level 1 for missing
    inputs, and no non-heirloom key.
  - Cross-implementation sweep: for all 14 items, item XP in `{0, xp_for_level(l) for l in 1..=99}` and skill levels
    `{1, 20, 40, 84, 85, 86, 99}`, compare every resolved field with a Kotlin dump (about 9,800 resolves).
  - Android tests against the wrapper: `HeirloomStatsTest` (10 tests, constructs `EquipmentData(...)` and
    `HeirloomBase(...)` with named arguments, so the generated records need the same defaults). **Not fully unchanged after
    the 2026-12-06 decisions:** the pickaxe case (`:74-79`, 4 matches of `miningEfficiency`) builds the heirloom with the
    legacy efficiency field, which the generated record no longer has (folded into `modifiers`, `core/modifiers.md`); it
    must construct the base/max `tool_efficiency` entry instead. The other nine tests (combat stats only) stay as they are.

## Open questions

- **Deferred, explicitly open: where the heirloom mirror-target stamp lives** (the `heirloom_mirror_targets` map keyed by
  session, `PlayerRepository.kt:218-237`) is decided by the sessions proposal, together with the home of
  `flow_elapsed_ms`. This proposal only fixes the lookup rule and the weapon-style filter (see Shape).
- **Bulk overlay semantic for filtered maps** (`InventoryViewModel.kt:158`): the wrapper must overlay only keys that
  the caller passed. Confirm in integration, or drop the map argument and always return the 14 heirlooms.
- **Documents outside `proposals/` that should change:** `docs/proposals/core/content-types.md` (the `EquipmentData` row:
  `slot` is a closed `EquipSlot` enum with 19 values, new `tags`, `modifiers`; **no** `heirloom_slot`; rule V08 extended
  as listed under Content; V-rules for modifiers, see `core/modifiers.md`); `crates/if-content` `schema/combat.rs:177-259`
  (`slot` typed as `EquipSlot`, `tags`, `modifiers`); `docs/design/content-and-text.md` (closed vocabularies: `EquipSlot`
  only); `docs/design/bindings.md` (saturating conversion); `docs/design/state-model.md` (loadout positions
  weapon_atk/_str/_ranged/_magic as state, not content); `docs/domains/combat/rules.md` (heirloom formula, one-factor
  lerp, gate level, the lookup rule) once implemented. Rationale for the gear model:
  [ADR 0003](../../architecture/decisions/0003-equipment-modifiers-tags-and-sets.md).

## Decision log

- `2026-12-06` — open: proposal written against Android `acb5e30`. Hand-derived numbers above were computed by reading, not
  by running Kotlin.
- `2026-12-06` — adapted (fidelity changed from faithful to adapted): authors answered the open questions. (1) The item-level
  cap derives from the single `MAX_LEVEL`. (3) Unsigned core types, saturating FFI. (4) `round_half_up` dropped; Rust
  rounding documented as an accepted, irrelevant deviation. (7) Gate level 85 is an `if-core` constant. (8) An explicit
  optional `heirloom_slot` field on `EquipmentData` (set on all 14 heirlooms) replaces the derived slot map; the real
  `slot` vocabulary was read from `sdk/content/equipment.json`: 19 values, closed, so `slot` becomes a closed `EquipSlot`
  enum, plus a second closed enum `EquippedSlot` for `heirloom_slot` (weapons are keyed `weapon_atk/_str/_ranged/_magic`).
  (9) The validator warns when `heirloom_base` exceeds the maximum stats; `resolve_all` returns only the resolved heirloom
  entries (all heirlooms, defaults XP 0 / level 1). (11, 12) Heirloom efficiency becomes base/max `GearModifier` entries,
  lerped with the same factor as the stat fields, which stay plain fields. Still open: the weapon mirror-target rule (sessions
  proposal) and the overlay semantic for filtered maps.
- `2026-12-06` — adapted (decision value unchanged; **revises decision 8 above**): authors dropped the explicit
  `heirloom_slot` field, the second enum `EquippedSlot` and `slotForSkill` entirely. The SDK finds the heirloom to credit
  by looking through the equipped items for one whose `heirloom_skill` equals the skill, and for weapons additionally
  requires `combat_style` to match the fighting style (`heirloom_for_skill`). Rationale: Android's slot map is redundant
  (`PlayerRepository.kt:188-240` already checks `heirloomSkill == skill`; an item can only be worn in a position that
  fits it). Only `EquipSlot` (19 content values) remains; loadout positions are a state-model concern. Validator: an
  heirloom must have `heirloom_skill`; no `heirloom_slot` rule. The weapon-slot stamp at session start stays as in Android
  (fighting style filter). Heirloom mirror-target stamping home stays open (sessions proposal). Gear model rationale:
  ADR 0003.
- `2026-12-06` — implemented `if-core::modifiers::heirloom`: `GATE_LEVEL`, `xp_cap`, `level`, `scale_fraction` (`f32`, Kotlin's operation order), `resolve` (returns `Cow`, so a non-heirloom is not copied; every `base`/`max` modifier lerps with the same factor and becomes a plain value), `resolve_all` (heirlooms only), `owned_heirloom_keys`, `heirloom_for_skill` (item data, lower key on a tie; the style is a string until `combat_style` is closed). `HeirloomBase` gained a `Default` (stats 0, efficiency 1.0). Parity cases of `HeirloomStatsTest` in `crates/if-core/tests/heirloom_tool.rs`.
