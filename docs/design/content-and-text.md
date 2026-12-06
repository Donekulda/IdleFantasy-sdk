# Content and text

Game data loading and validation, text references and localization. Decisions:
[ADR 0002](../architecture/decisions/0002-content-model-layers-and-text.md).

> Status: draft. Written: tables, layers and manifests, requirements, traits. To come: text (`if-text`).

## Tables

`if-content` reads every table listed in `Table` (`crates/if-content/src/table.rs`), the single source of truth for
which files exist and how they are stored. `Table::name()` equals the `Content` field (`quests`,
`town_buildings`); `Table::shape()` gives the storage:

| Shape | Storage | Example |
| --- | --- | --- |
| `File(path)` | one JSON object keyed by entry key | `ores.json` |
| `KeyedList(path)` | one JSON array whose entries carry their key, read into a map | `thieving_npcs.json` (`key`), `prestige_paths.json` (`skill`) |
| `List(path)` | one JSON array whose entries carry their id, file order kept | `mercenaries.json`, `blessings.json`, `daily_quests.json` |
| `Family(dir)` | one object per file, keyed by its `name` (`id` for trade routes) | `dungeons/spider_den.json` |
| `Single(path)` | one object that is a single entry | `pet_arena.json`, `house_tiles.json` |

## Layers

Content loads as an ordered list of layers: the base (the SDK's `content/`) first, then the mods the client
passes, the last one winning.

```rust
let my_mod = DirSource::new("mods/spiders"); // any ContentSource
let content = Content::embedded_with(&[Layer::new("spiders", &my_mod)])?;
// or, with any base: Content::load(Layer::new("base", &base_source), &[/* mods */])
```

`Content::embedded()`, `from_source()` and `from_dir()` load a single base layer.

### Merge rules

| Shape | A later layer ... | Removal |
| --- | --- | --- |
| `File` | replaces the whole entry with the same key, adds new keys | `"key": null` |
| `Family` | replaces the entry named by the file's `name`, whatever the file is called | a file containing `null` removes the entry named by its file stem |
| `KeyedList`, `List` | replaces the entry with the same id in place, appends new ids | none (an array entry cannot be `null` and still carry an id) |
| `Single` | replaces the object | none |

- Entries are replaced whole, never field by field.
- Every table file of the base must exist; a mod may contain any subset (a missing file changes nothing).
- Within one layer, the same key twice in an object, the same id twice in a list (`DuplicateKey`) and the same
  `name` in two files of one family (`DuplicateName`) are load errors.
- Validation runs on the merged result, with the same rules for every layer.

### Provenance

`Content::layers()` lists the loaded layers (`LayerInfo`: name, version, content version), base first.
`Content::origin(table, key)` returns the last layer that set the entry and the file it was read from
(`dungeons/my_spiders.json` for a family file, the table file otherwise); single-object tables use the empty
key. Every `ContentError` and `ValidationIssue` names the layer:
`[spiders] dungeons/my_spiders.json @ enemy_spawns[0].enemy: unknown enemy ...`.

### Manifest and ignore patterns

A layer may carry `layer.json` at its root; unknown keys are ignored as everywhere in the content:

```json
{ "name": "spiders", "version": "1.2.0", "content_version": 1, "ignore": ["drafts/", "*.bak.json"] }
```

- `name` replaces the name the client gave the layer.
- `content_version` is the content format version; the base declares it (`content/layer.json`) and saves record
  it (`Content::content_version()`).
- `ignore` adds patterns to the defaults `.*`, `_*` and `layer.json`. A pattern ending in `/` matches a folder
  prefix (`drafts/`); a pattern containing `/` matches the whole relative path (`dungeons/*.json`); any other
  pattern matches any single path segment (`*.bak.json`, `.*`). `*` matches any characters except `/`.

### Strictness

Every `.json` file of a layer that is neither ignored nor read by a table is an error (`UnknownFile`), so a
misspelt file name (`ore.json`) does not silently do nothing. Other files (`README.md`, art, later `locales/`)
are left to the client.

### Sources

`ContentSource` is the port a layer is read through: `read(path)` and `files()` (every file of the tree,
recursive, sorted, `/`-separated). Sources report `SourceError::{Missing, Io}`; the loader adds layer and path.
The crate ships `EmbeddedContent` (feature `embedded-content`) and `DirSource` (feature `fs`).

## Requirements

Entries carry `requires`, a `Requirement` expression (`crates/if-content/src/requirement.rs`). Every node is a
JSON object with exactly one key; a bare list is `and`; `[]`, the default, is always met.

| Node | JSON | Met when |
| --- | --- | --- |
| `and`, `or` | `{"or": [...]}` | all / any operands |
| `not` | `{"not": x}` | `x` is not met |
| `nand`, `nor` | `{"nor": [...]}` | not all / none |
| `xor` | `{"xor": [...]}` | exactly one operand (not odd parity) |
| `at_least`, `at_most` | `{"at_least": {"n": 2, "of": [...]}}` | at least / at most `n` operands |
| `skill_level` | `{"skill_level": {"skill": "mining", "level": 30}}` | skill level >= `level` |
| `total_level`, `combat_level` | `{"total_level": 500}` | sum of skill levels / combat level >= value |
| `guild_level` | `{"guild_level": {"guild": "mages", "level": 3}}` | guild level >= `level` |
| `flag` | `{"flag": "story_kurzul"}` | the player state has the flag |
| `entry` | `{"entry": {"table": "quests", "key": "mining_2"}}` | the player has the entry (quest completed, dungeon unlocked, building built: the meaning is the table's) |
| `badges` | `{"badges": 3}` | at least that many pet arena badges (defeated trainers) |

`Requirement::evaluate(&state)` short-circuits against a `RequirementState` (implemented by the engine in
Phase 3); `explain(&state)` returns every node with its outcome, computed only on request.

### Legacy gate fields

Until each domain is restructured, the gate fields imported from Android stay in the schema and are folded into
`requires` after the layers are merged: `requires = and(explicit requires, converted fields)`; trivial gates
(level <= 1, `false` flags) produce nothing.

| Field | Becomes |
| --- | --- |
| `level_required` of ores, trees, fish, agility courses, logs, runes, thieving NPCs, recipes | `skill_level` of mining, woodcutting, fishing, agility, firemaking, runecrafting, thieving, the recipe's skill |
| spells `magic_level_required`, crops `farming_level_required`, blessings `prayer_level_required` | `skill_level` magic, farming, prayer |
| trade routes `level_required`, marketplace `mercantile_level_required` | `skill_level` mercantile |
| building tiers `construction_level_required`, house items `level_required` | `skill_level` construction |
| equipment `requirements` | one `skill_level` per skill |
| daily/weekly `level_required` | `skill_level` of `skill`; for `combat`, `or` over the six combat skills |
| quests `requires_previous`, `requires_dungeon_unlock` | `entry` quests / dungeons |
| guild quests `guild_level_required` | `guild_level` of `guild` |
| bosses `combat_level_required` (not for raids), `total_level_required` | `combat_level`, `total_level` |
| bosses `requires_dock`, `requires_monument`, `requires_story` | `entry` town_buildings `dock`; `flag` `monument_complete`; `flag` `story_kurzul` |
| dungeons `recommended_level` | `combat_level` of `recommended_level - 5` |
| skilling dungeons `level_required`, `requires_previous_unlock` | `skill_level` of `skill`; `entry` dungeons |
| pet arena zones `badges_required` | `badges` |

Not folded, because Android never enforces them: fletching and carnival `requirements`, guild daily
`guild_level_min`/`guild_level_max` (a preferred bracket that widens). Dungeons' `lore_unlock_only` is the
dungeon's own unlocked state, not a requirement. The Android sources for each meaning are cited in
`crates/if-content/src/legacy.rs`.

### Validation

- V17: `entry` leaves name existing entries (any table), skills and guilds are known, `at_least n` has `n`
  operands.
- V18: no cycle over positive references across all tables. `not`, `nand`, `nor` and `at_most` flip polarity
  (`not(not(x))` is positive), only positive references are edges, and `xor` operands are edges whatever their
  polarity. Mutual exclusion (`a: not b`, `b: not a`) is allowed. Each cycle group is reported once, with a path
  and the layer of each entry: `requirement cycle: quests/a [base] -> quests/b [my_mod] -> quests/a [base]`.
- No separate "progression has a root" rule: without positive cycles every group already has an entry without
  positive references.

## Traits

`traits: { tag: { params } }` binds behaviour to data (`crates/if-content/src/traits.rs`). The tag set is closed;
an unknown tag or a missing, unknown or mistyped parameter does not stop loading but is a validation error
(V19) naming file, key and layer. Current tags: `food { heals }` (from cooking `healing_value` > 0) and
`two_handed {}` (from equipment `two_handed`). Explicit traits win over folded legacy fields.

