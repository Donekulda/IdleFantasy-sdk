# ADR 0002: Content model, layers, requirements and text

> Status: accepted (2026-12-05). Implementation is phased; see *Consequences*. The layer, `layer.json`,
> `locales/` path and UI-text clauses are superseded by [ADR 0011](0011-content-packs.md).

## Context

Phase 0 ported the Android game data (`assets/data`, `data/json/*.kt`) into the `if-content` crate. The porting
proposal [`content-types`](../../proposals/core/content-types.md) and the first implementation disagreed on
ordering, integer types, the XP table and loading. A design review with the authors (2026-12-04/05) settled those
points and, beyond them, how content is owned, extended by mods, gated by requirements and translated. Every
question, the options considered and the reasons for each choice are recorded in the
[design review](../../process/design-reviews/2026-12-05-content-model.md).

Findings that drove the decisions:

- Android has no item registry (names live only in string resources), hardcodes `Skills.ALL`, and never loads
  `xp_table.json` (`XpTable.kt` uses a formula).
- Android's only order-dependent game logic is `pets.values.firstOrNull { it.boostedSkill == skill }`
  (e.g. `PlayerRepository.kt:1685`, `SkillsViewModel.kt:1130`): nine skills have several pets, and file order
  decides which one is "the skill's pet". All other lookups are by key or by unique values.
- File order in the JSON tables is part design (grouping) and part history (appended entries); sorting by level
  reproduces it in only 4 of 22 tables. RFC 8259 gives JSON object member order no meaning.

## Decision

### Content model

- Tables are `KeyMap`s: sorted by key (`BTreeMap`), deterministic, **no meaning in order**. A duplicate key inside
  one JSON object is a load error; missing required keys and `null` in required fields are errors; unknown keys
  are ignored.
- Numbers are unsigned where a value cannot be negative; the Kotlin-facing wrapper converts to `Int`/`Long`.
  Rust code uses `saturating_sub`/`checked_sub` for differences.
- The XP curve is the formula (Phase 1). `xp_table.json` is a parity fixture in `sdk/fixtures/android/`, not
  content.
- One skill table; gathering data is `Option<GatheringData>`.
- Loading goes through the public `ContentSource` port; `from_dir` is behind the `fs` feature.
- An entry's key appears once: as the map key, or as the file name of a directory family.

### Order

- The SDK defines **no display order**. Each client keeps UI order in its own assets (format: Phase 3).
- Game logic never depends on order: it uses keys or explicit relationships. The skill-session pet becomes a
  `skill_pets` table `{ pet, chance, per: frame | harvest }` keyed by skill.
- Arrays keep position meaning only for genuine sequences and price lists (house `rooms`, `expansion`).

### Requirements

- Every entry may carry `requires`: a JSON expression tree with `and`, `or`, `not`, `nand`, `nor`, `xor` (exactly
  one), `at_least`, `at_most` over typed leaves (skill level, entry, flag, total level, ...). A bare list is `and`.
- One Rust `Requirement` type; legacy fields (`level_required`, `requires_previous`, `badges_required`, ...) are
  converted into it until their domain is restructured.
- Requirements may reference any table. Validation checks that references exist and that there are no cycles
  over references that unlock positively (references under `not`/`nand`/`nor` are excluded, `xor` counts both
  ways), so mutual exclusion is allowed.
- Progressions that Android encodes by array position (pet arena trainer ladder, prestige node chains) state
  their predecessors in `requires`.
- The SDK offers `explain()`: the expression with pass/fail per node, computed only on request.

### Data-driven behaviour

- Items (a real item table), skills and combat guilds become data, bound to code by **traits**:
  `traits: { tag: { params } }`, read into a typed enum. The tag set is closed: an unknown tag or a missing
  parameter is a validation error.

### Ownership, layers and mods

- The SDK owns `content/`. It was imported from IdleFantasy-android at `acb5e303`; Android data is no longer
  imported (translations excepted, below), and the format may change. Parity tests use fixtures frozen at that
  commit, never the live content.
- Content is restructured **one domain at a time** (Phases 1-4), each through its proposal, following these
  conventions: `requires`, `traits`, keys once, no meaning in object order, no display text (keys only).
- Content loads as **layers**: the base (SDK content) first, then mods in a client-controlled list; the later
  layer wins. A later layer replaces whole entries, `null` removes an entry, validation runs on the merged
  result, and every entry records the layer it came from. Mod layers may be partial; an unrecognised `.json`
  file and the same `name` twice inside one layer are errors.
- A layer may have a `layer.json` manifest: `name`, `version`, `ignore` patterns (`*` and folder prefixes).
  Ignored by default: `.*`, `_*`, `layer.json`. The base manifest carries the `content_version` saves record.

### Text

- Content holds no display text. Game text belongs to the SDK (`if-text`), UI text to each client.
- Source format is Fluent (`.ftl`), compiled at build time into an embedded table. One message per object
  (`item-iron_ore`) with attributes (`.desc`); glossary words are Fluent terms (`-session`). Untranslated
  strings are omitted (English fallback at runtime); strings confirmed identical to English stay as copies.
- Translators use Weblate. Android translations are imported **once**, when `if-text` is built; placeholders are
  named mechanically (`$arg1`) and renamed per domain.
- Mods ship `locales/<lang>/*.ftl` under the same layer rules and may add languages.
- Text problems (missing English, mismatched placeables) are **warnings**. `validate()` returns errors and
  warnings separately; CI fails on warnings in the base layer.

## Consequences

- Implementation order: (1) Phase 0 crate rework (done with this ADR: `KeyMap`, `ContentSource`, merged skills,
  `ValidationReport`, XP fixture); (2) layers and manifests (done: `Table`, `Layer`, `layer.json`, provenance,
  see [content and text](../../design/content-and-text.md)); (3) the `Requirement` and traits frameworks (done: `requires`, legacy fields folded, rules V17-V19);
  then each domain's restructuring in Phases 1-4, and `if-text` with the translation import.
- Android adoption step 2 (`content via the SDK`) reads restructured content through the bindings; Android's own
  JSON and Kotlin data classes are not kept compatible.
- Deferred: Weblate hosting; client UI-order files (Phase 3); saves when data-driven skills change (Phase 5); a
  full satisfiability check of requirement expressions; requirement evaluation against player state (Phase 3).
