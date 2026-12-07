# Proposal: LightArmorTest (hide and robe armour lines)

- **Decision:** adapted
- **Fidelity:** adapted
- **Reference:** IdleFantasy-android @ `acb5e303`

The Android unit is a unit test, not game logic. It checks the data of the 2.1.0 ranged (hide) and magic (robe)
armour lines and then simulates fights to prove the lines are worth wearing. This proposal splits it in two:
**(a)** the two data checks become `if-content` validator rules **V24** and **V25**, implemented now; **(b)** the two
damage comparisons wait for the Phase 4 combat simulator.

## Origin

- **Source:** `app/src/test/kotlin/com/fantasyidler/simulator/LightArmorTest.kt:21-108`. It reads three assets
  directly (`:30-32`): `app/src/main/assets/data/equipment.json`, `recipes/crafting.json`, `enemies.json`; plus
  `runes.json` (`:55`) and `dungeons/dragon_lair.json` (`:64`). Data classes: `data/json/CraftingRecipe`, `EquipmentData`,
  `EnemyData`, `DungeonData`. The only production code that names the two recipe types is the category label in
  `app/src/main/kotlin/com/fantasyidler/ui/viewmodel/CraftingViewModel.kt:115-116` (`"ranged_armour"`, `"magic_armour"`).
  No production code reads `LightArmorTest`.
- **Kind:** unit test over JSON content (two data-consistency checks, two simulator property checks).
- **Purpose:** keep the new armour lines usable: a recipe that produces an item the player cannot wear, or needs a
  material nobody can get, would be a dead end in play; and the lines must be worth wearing against plate.
- **Behaviour:**
  1. `armourTypes = {ranged_armour -> ranged, magic_armour -> magic}` (`:34`).
  2. Test 1 (`:36-48`): take every crafting recipe whose `type` is in `armourTypes`. Assert there are exactly **56**
     ("7 tiers x 4 pieces x 2 styles", `:39`). For each recipe key: an `equipment.json` entry with the same key exists
     (`:41`); its `combat_style` equals the style of the recipe type (`:43`); its `slot` is one of `head, body, legs,
     boots` (`:44`); its style offence bonus is `> 0` (`ranged_attack_bonus` for ranged, `magic_attack_bonus` for magic,
     `null` counts as 0; `:45-46`).
  3. Test 2 (`:50-61`): `dropped` = every `item` in every enemy `drop_table` of `enemies.json` (only `drop_table`;
     `always_drops` are not read, `:52-54`); `runes` = keys of `runes.json`; `crafted` = keys of `crafting.json`.
     `inputs` = all material keys of recipes whose type is an armour type **or** `"material"` (`:57`). Every input must be in
     `dropped`, `runes` or `crafted` (`:58-60`). So a hide is accepted if an enemy drops it, `leather` if a recipe makes it
     (and `cowhide` is checked as an input of the `material` recipe `leather`).
  4. Test 3 (`:72-89`), ranger: dungeon `dragon_lair` with `safeZone = true` (`:63-64`, so the player cannot die and the
     result measures damage only), `CombatSimulator.simulateDungeon` (`CombatSimulator.kt:24-57`) with attack, strength and
     ranged level 50, defence `50 + armour defence`, HP 60, style `"ranged"`, weapon bonus = `yew_longbow` + armour ranged
     attack, ranged strength = bow + armour, 100 000 `runite_arrow` with strength bonus 49. Runs seeds `1..10` for
     serpentskin (`serpentskin_coif/body/chaps/boots`) and for runite plate (`runite_full_helmet/platebody/platelegs/boots`)
     and sums frame XP (`:67-68`; more damage means more kills means more XP). Asserts `inHide > inPlate` (`:88`).
  5. Test 4 (`:91-107`), mage: same dungeon, level 50, style `"magic"`, `staff_of_death`, `spellMaxHit = 20 + staff magic damage +
     armour magic damage`, arcane robes (`arcane_hat/robe_top/robe_bottom/boots`) against the same plate. Asserts
     `inRobes > inPlate` (`:106`).
  6. Randomness: `kotlin.random.Random(seed)` per run, seeds 1..10. Time: none (tick simulation inside the simulator).
     The two comparisons are ordinal (greater than), not exact values.
- **Inputs / data:** see Source. The two data tests read only JSON; the two simulator tests need `CombatSimulator`,
  `DungeonData` and the armour stats.
- **State & side effects:** none (test only).
- **Callers:** the JUnit run only. Existing neighbours that cover the same area: `CombatSimulatorTest` (simulator), no other test
  checks the 56 pieces (`unverified`: searched `app/src/test` for `ranged_armour|magic_armour`, only this file hits).
- **Platform coupling:** `java.io.File` asset lookup relative to the module directory (`:25-28`); `kotlinx.serialization`
  decoding. Nothing in the rules is Android-specific.

## Proposal

- **Target:** (a) `if-content`, `crates/if-content/src/validate.rs`: two new rules, **V24** and **V25**, new methods on
  `Check` called from `run` (after `equipment_sets`, before `requirements`). (b) `if-core::sim::combat` (Phase 4
  `CombatSimulator`), a test in `sdk/crates/if-core/tests/` or `sim/combat.rs`; no proposal-time module decision beyond
  that (the combat simulator proposal does not exist yet).
- **Replaces:**
  - **Adoption step:** (a) step 2 (content): the rules run on the SDK content copy (`content/equipment.json`,
    `content/recipes/crafting.json`, `content/enemies.json`, ...). They are in force from the moment they are implemented,
    independent of Android. (b) step 3 (collect/settlement and modifiers) at the earliest: it needs `sim::combat`, which the
    architecture places in Phase 4 (`unverified`: the phase name comes from the caller; no document under `sdk/docs` names
    "Phase 4" for the combat simulator yet).
  - **Removed from Android:** a test file only, no production code. `LightArmorTest.kt:36-61` (the two data tests) and the
    helpers `dataFile`, `equipment`, `recipes`, `enemies`, `armourTypes` they alone use (`:23-34`; `enemies` and `equipment`
    stay while tests 3 and 4 exist) are deleted **when Android loads its content from the SDK** (step 2): from then on
    there is no Android copy of the JSON to guard, and the SDK validator is the guard. `LightArmorTest.kt:63-107` (DPS tests)
    are deleted when the SDK-backed `CombatSimulator` wrapper replaces `simulateDungeon` (Phase 4 step) and the Rust test
    of (b) exists. No JSON assets move because of this proposal.
  - **Stays in Android:** until those steps, the whole file stays and runs unchanged. The Android recipe-category label
    `CraftingViewModel.kt:115-116` stays (UI). Nothing is scheduled, persisted or notified.
  - **Kotlin-facing surface:** none new for the tests. The validators are reachable through the existing content
    validation result (`ValidationReport { errors, warnings }`, each `ValidationIssue { layer, file, key, message }`)
    that `if-ffi` exposes with the content handle; a build or CI step on the Android side that wants to keep the guard
    can call it on the shipped content:

```kotlin
// Generated by UniFFI (package uniffi.if_ffi); the report type already exists for content validation.
data class ValidationIssue(val layer: String, val file: String, val key: String, val message: String)
data class ValidationReport(val errors: List<ValidationIssue>, val warnings: List<ValidationIssue>)
class ContentHandle { fun validate(): ValidationReport }
```

  - **Call-site changes:** none in production code. In tests: after step 2 `LightArmorTest` shrinks to the two DPS tests
    (still reading assets); after Phase 4 those two call the SDK-backed `CombatSimulator.simulateDungeon` wrapper
    unchanged and the Rust test of (b) is added; the file may then be deleted if the integrator prefers a single place.
  - **Behaviour change for players:** none. No rule that a player meets changes.
  - **Data migration:** none. No save field, Room table or `import_android_export` path is involved.
- **Shape:** (a) Rust sketch inside `validate.rs`; no new public API (`Content::validate` already returns the report).

```rust
impl Check<'_> {
    /// V24: armour recipes make wearable armour of their style.
    fn armour_recipes(&mut self) { todo!() }
    /// V25: armour recipe materials can be obtained.
    fn armour_materials(&mut self) { todo!() }
}

/// Recipe kinds the rules treat as armour lines, and the combat style each must produce.
const ARMOUR_RECIPE_KINDS: [(&str, CombatStyle); 2] =
    [("ranged_armour", CombatStyle::Ranged), ("magic_armour", CombatStyle::Magic)];
/// Slots a hide or robe piece may occupy.
const ARMOUR_SLOTS: [EquipSlot; 4] =
    [EquipSlot::Head, EquipSlot::Body, EquipSlot::Legs, EquipSlot::Boots];
```

  (b) deferred; the intended test shape (not a signature of the simulator, which has no proposal yet):

```rust
/// Property test, Phase 4: summed XP over seeds 1..=10, safe-zone `dragon_lair`, level-50 loadouts.
fn armour_line_beats_plate(style: CombatStyle, line: [&str; 4], plate: [&str; 4], weapon: &str) -> (u64, u64) { todo!() }
```

- **Exact rules (a):**
  - **V24 (error) "armour recipes make wearable armour".** For every entry `k` of `recipes/crafting.json` whose `type` is
    `ranged_armour` (style `ranged`) or `magic_armour` (style `magic`):
    1. `k` must exist in `equipment.json`, else `no equipment entry for this armour recipe` (issue on table
       `CraftingRecipes`, entry `k`, path `type`);
    2. that entry's `combat_style` must equal the recipe's style, else `combat style is X, the recipe makes Y armour`
       (issue on `Equipment`, entry `k`, path `combat_style`; `None` counts as a mismatch);
    3. its `slot` must be `head`, `body`, `legs` or `boots`, else `armour slot must be head, body, legs or boots`
       (path `slot`);
    4. its offence bonus for the style (`ranged_attack_bonus` for ranged, `magic_attack_bonus` for magic; `None` is 0)
       must be `> 0`, else `armour needs a positive <style> attack bonus` (path `ranged_attack_bonus` or
       `magic_attack_bonus`).
    The recipe `output_quantity` is not checked. The count 56 is **not** a rule (see Deviations).
  - **V25 (warning, CI-rejected for the shipped base, like other warnings) "armour materials can be obtained".** Let the *roots*
    be the crafting recipes of kind `ranged_armour`, `magic_armour` or `material`; let the *inputs* be the material keys of
    the roots, extended transitively: a material that is itself the key of a crafting recipe adds that recipe's materials.
    A material is **obtainable** if it is any of: an item in an enemy `drop_table` or `always_drops` (`enemies.json`); an
    item in a dungeon `rare_drops`; an item in a skill gathering `drop_tables` or a thieving NPC `loot_table`; a key of
    `runes.json`; the key of any crafting recipe (a crafted intermediate; its own inputs are then checked by the transitive
    step). Otherwise one issue per (recipe, material): `material X of recipe K has no drop, rune or recipe source`
    (table `CraftingRecipes`, entry `K`, path `materials.X`). A material that is only a key of `runes.json` while no recipe or
    drop uses it is not an issue for V25.
  - Severity reasoning: V24 describes data that is broken for every content set (unwearable item); V25 can be satisfied by a
    source the validator does not see (a mod's quest reward, shop, event), so it follows the existing convention "warning:
    tolerated for mods, rejected for the shipped base" (`validate.rs:115`).
- **Engine integration:** (a) none: validation runs at content load/CI; no command, event, view or state. (b) none beyond the
  combat simulator's own proposal: it consumes loadouts and emits sessions; the test only reads the result.
- **Content:** no schema change and no new file. (a) reads `equipment`, `crafting_recipes`, `enemies`, `dungeons`, `runes`,
  `skills` gathering tables, `thieving_npcs` as already loaded into `Content`. The recipe `type` stays a free `String`
  (`schema/skills.rs:286`), so the two kinds are recognised by value; see Open questions on an enum. (b) needs the shipped
  `dungeons/dragon_lair.json` and the 12 pieces and 2 weapons the tests name; no content change.
- **Determinism & time:** (a) pure and deterministic over loaded content; no RNG, no clock. (b) uses the SDK seeded RNG;
  Kotlin `Random(seed)` sequences are **not** reproduced bit for bit unless the RNG proposal ports that generator
  (`unverified`), so (b) asserts the same ordinal inequality over seeds 1..10 and does not compare the XP sums numerically.
- **Text:** none; validation messages are developer-facing English, as for V22 and V23.
- **Persistence:** none.
- **Deviations:**
  1. **Test becomes validator rules (a).** Reason: the rules concern content integrity, which belongs next to the other
     cross-reference rules and also protects mod content and layered content, not only the shipped JSON. Cost: none in play;
     Android loses its in-repo guard once it adopts SDK content (the SDK CI holds it).
  2. **No "exactly 56 recipes" assertion.** Reason: a count is a snapshot of the base game, not a rule; a mod adding a tier
     would fail it. The base count is checked once as a plain Rust test over the shipped content (7 tiers x 4 pieces x 2
     styles = 56), not in the validator.
  3. **V25 is a warning and accepts more sources** than Android (also `always_drops`, dungeon rare drops, gathering and
     thieving drops) and follows crafted intermediates transitively instead of only `type == "material"`. Reason: Android's
     list is an arbitrary subset of the ways to obtain an item (`always_drops` is ignored at `:52-54`); a transitive walk finds
     the same dead ends for any recipe chain. The shipped content is expected to give the same result under both
     definitions (`unverified`; verify by running both over the current JSON).
  4. **V24 slot and style use the closed enums** (`EquipSlot`, `CombatStyle`) instead of strings; an unknown value is already a
     load error, so the string-set check cannot fail differently.
  5. **(b) deferred.** The DPS tests need the combat simulator, which does not exist in the SDK yet; Android keeps them.
- **Alternatives:**
  - Port all four tests to Rust tests only (no validator rules): simpler, but mod and layered content would not be checked.
  - Make V25 a hard error: matches the Android test, but would reject mods whose materials come from a source the validator
    cannot see.
  - Generalise V24 to "every equipment item with `combat_style` ranged/magic and an armour slot must have a recipe": rejected
    here, the base game also has dropped and shop armour.
  - Express (b) as a balance table in content (expected ordering of armour lines) instead of a simulation: cheaper to run but
    cannot catch a simulator or stat regression.
- **Parity tests:**
  - **V24, positive:** shipped `content/` produces no V24 error: the 56 recipes (`ranged_armour` x 28, `magic_armour` x 28) all map to
    equipment entries with matching `combat_style`, a slot among head/body/legs/boots and a positive offence bonus (spot
    values: `serpentskin_coif` head, ranged, `ranged_attack_bonus 6`; `serpentskin_body` body, ranged, `11`).
  - **V24, negative (inline content):** recipe `x` of kind `ranged_armour` with (i) no `x` in equipment, (ii) `combat_style`
    `magic`, (iii) slot `shield`, (iv) `ranged_attack_bonus` absent or `0`, (v) `combat_style` absent: each yields exactly
    one error with the path given above; a `magic_armour` recipe with only `ranged_attack_bonus > 0` yields the (iv) error.
  - **V25, positive:** shipped content yields no V25 warning; `leather`, `cloth`, `silk_cloth` are accepted as crafted, and their
    inputs `cowhide`, `wool`, `spider_silk` are accepted as enemy drops (assumption from the Android test passing;
    `unverified` per key, only 4 matches of `serpent_hide|cowhide|wool|spider_silk` in `content/enemies.json`); runes
    `earth_rune ... blood_rune` accepted as runes.
  - **V25, negative:** a `ranged_armour` recipe with material `phantom_hide` that no table mentions warns once with
    `materials.phantom_hide`; the same material added to an enemy `always_drops` clears the warning; an armour recipe
    using a `material` recipe whose input has no source warns on the `material` recipe, not on the armour recipe.
  - **Count:** a plain test asserts 56 armour recipes in the shipped content.
  - **Android tests that should pass unchanged:** `LightArmorTest` tests 1 and 2 pass against the Android JSON until step 2 and
    are then superseded by V24/V25. After Phase 4 the SDK-backed wrapper must pass tests 3 and 4 unchanged: `inHide > inPlate` and
    `inRobes > inPlate` over seeds 1..10 (the Rust version asserts the same inequality; the XP values themselves differ with
    the RNG).
  - **(b) Rust test (Phase 4):** with `dragon_lair` set to a safe zone, level 50 attack/strength/defence-base/ranged/magic,
    HP 60, `yew_longbow` plus 100 000 `runite_arrow` (strength 49) for the ranger, `staff_of_death` with
    `spell_max_hit = 20 + staff + armour` for the mage: hide XP > plate XP and robe XP > plate XP, summed over seeds 1..=10.

## Decided (2026-12-07)

- **Decision value.** New proposals use `open` (the lifecycle in `docs/process/proposal-workflow.md` has no `proposed`).
- **V24 is an error, V25 is a warning.** A review ran the broader transitive obtainability definition over the shipped content and
  found no unobtainable material, so a warning keeps CI green. It can be promoted to an error later. Marketplace stock, quest,
  seasonal and boss sources are not counted yet; adding them later only widens what is obtainable.
- **Recipe kind stays a string for now.** Closing `CraftingRecipe.kind` into an enum (shipped kinds: `jewelry`, `ranged_armour`,
  `magic_armour`, `material`) is a separate follow-up, like `EquipSlot` and `CombatStyle` before it. V24 and V25 are the consumers to
  update then.
- **Kotlin `Random` is not ported.** Part (b) keeps Android's ordinal assertions (hide XP > plate XP, robe XP > plate XP, summed
  over seeds 1..=10).
- **Combat simulator naming.** `sim::combat` has no proposal or design document yet; the combat simulator will be proposed
  separately, so part (b) says "the combat simulator" and not "Phase 4" until a design document names it.

## Still to do when implemented

- `docs/proposals/core/content-types.md` (rule table: add V24, V25 after V23); `docs/design/crate-layout.md:60` ("rules V00 to
  V23" becomes V25); `docs/design/equipment-modifiers-and-sets.md:173` (rule id list); `docs/domains/combat/rules.md` (the two rules).

## Decision log

- `2026-12-07` — open: proposal written against Android `acb5e303`. Nothing was run; ids V24 and V25 are the next free ones
  after V23 (`crates/if-content/src/validate.rs:688`, no V24 in the code base).
- `2026-12-07` — open questions answered by the authors (see Decided); the review confirmed the shipped recipe kinds and that
  V24 passes on the shipped content is still to be checked when the rule is written.
- `2026-12-07` — adapted, part (a) implemented: validator rules V24 (error) and V25 (warning) in `crates/if-content/src/validate.rs`, tests in
  `crates/if-content/tests/armour.rs`; the shipped content passes both with no warnings. Part (b), the two damage comparisons, waits for the combat simulator.
