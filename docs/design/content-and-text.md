# Content and text

Game data loading and validation, text references and localization. Decisions:
[ADR 0002](../architecture/decisions/0002-content-model-layers-and-text.md) (content model, requirements, text) and
[ADR 0011](../architecture/decisions/0011-content-packs.md) (packs, layout, namespaces).

> Status: draft. Written: packs, tables, merge rules, requirements, traits. To come: assets, Fluent text,
> compiled bundles (ADR 0011, later phases).

## Packs

A content root is a folder of packs; each subfolder is one pack and its folder name is the pack `id`. The SDK
ships two packs in `sdk/content/`:

- `example`: a small, reference-closed sample of every table, embedded in the SDK (`Content::embedded()`) and the
  fallback base. Its `README.md` explains the layout.
- `android_base`: the Android game's content. Hosts ship it and select it like any other pack.

```
content/<pack>/
  content.index.toml
  data/<ns>/<table>/<descriptive>.json   one folder per table, many files
  data/<ns>/defines/*.json               singletons, variables, curves
  locales/<lang>/<ns>/<topic>.ftl        (later phase)
  assets/<ns>/{gfx,gui}/                 (later phase)
  _dev/                                  ignored (converter scripts, notes)
```

### Index

Every pack has `content.index.toml`:

```toml
id = "spiders"              # must equal the folder name
name = "More spiders"
version = "1.2.0"
kind = "mod"                # "base" | "mod"
format = { min = 1, max = 1 }
sdk = "0.1"
tags = ["dungeons"]
picture = "thumbnail.png"
description = "Adds a spider dungeon."
replace_paths = ["mercenaries"]
ignore = ["drafts/", "*.bak.json"]

[[depends]]
id = "android_base"
optional = false
```

- `format` is the content format range the pack is written for. A pack whose range excludes the SDK's
  `FORMAT` is rejected (`ContentError::Format`).
- `ignore` adds patterns to the defaults `.*`, `_*` and `content.index.toml`. A pattern ending in `/` matches a
  folder prefix (`drafts/`); a pattern containing `/` matches the whole relative path (`data/*/dungeons/*.json`);
  any other pattern matches any single path segment (`*.bak.json`). `*` matches any characters except `/`.
- `replace_paths` lists tables by name (`mercenaries`, `variables`) whose entries from earlier packs are dropped
  before this pack's files merge. A name that is no table with entries (a typo, or a single object such as
  `pet_arena`, which a pack replaces whole by supplying it) is an index error.

### Discovery and selection

```rust
let builtin = DirSource::new("content");
let mods = DirSource::new("mods");
let set = PackSet::discover(&[&builtin, &mods])?;   // reads every content.index.toml
for pack in set.packs() { /* id, name, kind, depends ... */ }
let content = set.load(&Selection::default())?;     // or Selection { base: Some(..), mods: Some(vec![..]) }
```

- Exactly one base is active; mods load over it in the order given.
- Without a host selection (`Selection::default()`), the base is the only non-`example` base, or `example` if
  there is none. Two non-`example` bases are `AmbiguousBase`.
- Mods are ordered by `depends`, then by `id`. A missing required dependency (`MissingDependency`) and a cycle
  (`DependencyCycle`) are errors; an optional dependency only orders.
- A host-given mod order must load every dependency before the mod that needs it, an optional one too when it is
  selected (`MissingDependency`). A mod selected twice is `RepeatedPack`.
- A duplicate pack id across roots is `DuplicatePack`, a folder without an index `MissingIndex`, an index whose
  `id` differs from its folder `PackId`, and a mod as base or a base among the mods `WrongKind`.
- `PackSet::load` loads what discovery saw: a pack whose index changed since is `PackChanged`, and the host
  discovers again.

`Content::embedded()`, `from_source()` and `from_dir()` load a single base pack. `Content::embedded_with(mods)`
and `Content::load(base, mods)` take `Layer`s directly.

## Tables

`if-content` reads every table listed in `Table` (`crates/if-content/src/table.rs`), the single source of truth.
`Table::name()` equals the `Content` field (`quests`, `town_buildings`) and the folder name under `data/<ns>/`.
Every `.json` file in a table folder is an object `id -> entry`; `Table::storage()` says how the entries are
kept:

| Storage | Meaning | Tables |
| --- | --- | --- |
| `Map` | entries keyed by id | most tables (`ores`, `trees`, `equipment`, `enemies`, `quests`, ...) |
| `Keyed` | keyed by id and carrying the id in a field, checked to match (`KeyMismatch`) | `skills`, `dungeons`, `skilling_dungeons`, `trade_routes`, `thieving_npcs`, `prestige_trees` |
| `Ordered` | kept as a list sorted by the entry's `order` field, ties by id | `mercenaries`, `blessings`, `daily_quests`, `weekly_quests`, `guild_daily_quests` |
| `Define` | a section of `data/<ns>/defines/` | `pet_arena`, `house_tiles`, `tower` (one object each), `variables`, `curves` |

- Files of one table merge in sorted file name order. Large tables are split by their natural field (equipment
  by slot, recipes by product kind, quests by skill, enemies by dungeon); `00_`/`99_` prefixes order files where it
  matters.
- Within one pack, the same id in two files of a table is `DuplicateKey`.
- `defines/*.json` files merge by top-level key in file name order: `variables` and `curves` merge per entry,
  the single objects (`pet_arena`, `house_tiles`, `tower`) are replaced whole.

## Namespaces

An ID is `namespace:key` ([ADR 0011](../architecture/decisions/0011-content-packs.md),
[ADR 0006](../architecture/decisions/0006-typed-ids.md)).

- In a file under `data/<ns>/`, a bare key means `<ns>:key`.
- The active base's namespace is the default one and is stored bare: with `android_base` as base, its
  `iron_ore` is `iron_ore`, and keys the SDK names in code (`mining`, `combat`, `variable("...")`) resolve in the
  base whatever pack that is. `Content::base_namespace()` names it; `Content::canonical(key)` drops it from a
  qualified key.
- A mod's own entries are `mymod:key` and coexist with the base's. A mod refers to a base entry by its full id
  (`android_base:iron_ore`); a bare key in a mod file means the mod's own entry.
- Reserved IDs are the exception: the keys SDK code names (`SKILLS`, `COMBAT_GUILDS`, `combat`,
  `UNLISTED_ITEMS`, `SDK_VARIABLES`, `SDK_FLAGS`, `SDK_KEYS` in `schema/registry.rs`; `is_reserved(key)`) stay
  bare in every namespace. `"skill": "combat"` in a mod means the SDK's `combat`, and an entry keyed `mining` in
  a mod's own folder overrides the shared `mining`. A pack's own entry under a reserved name, written in full
  (`my_mod:mining`), is allowed with a validation warning.
- Each part of `ns:key` must be snake_case (validation).

## Merge rules

- A later pack replaces the whole entry with the same id (written in full, `android_base:iron_ore`) and adds
  new ids. Entries are replaced whole, never field by field.
- `"id": null` removes an entry.
- `replace_paths` empties the named tables of earlier packs' entries before the pack's own files merge.
- A mod may contain any subset of tables.
- Validation runs on the merged result, with the same rules for every pack.

### Provenance

`Content::packs()` lists the loaded packs (`PackInfo`), base first. `Content::origin(table, key)` returns the
last pack that set the entry (an index into `packs()`) and the file it was read from. Every `ContentError` and
`ValidationIssue` names the pack:
`[spiders] data/spiders/dungeons/web.json @ enemy_spawns[0].enemy: unknown enemy ...`.

### Strictness

Under `data/`, every `.json` file that does not belong to a known table folder or `defines/` is an error
(`UnknownFile`), so a misspelt folder (`ore/`) does not silently do nothing. Files outside `data/` (`README.md`,
`locales/`, `assets/`) are not read by the data loader.

### Sources

`ContentSource` is the port a content root is read through: `read(path)` and `files()` (every file of the tree,
recursive, sorted, `/`-separated). Sources report `SourceError::{Missing, Io}`; the loader adds pack and path.
The crate ships `EmbeddedContent` (feature `embedded-content`, the `example` pack) and `DirSource` (feature
`fs`). `DirSource` stays inside its root, because a mods folder may be written by someone the host does not
trust: a path that leads out through `..` or a symbolic link is refused, and `files()` lists a symbolic link only
when it is a file inside the root.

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

