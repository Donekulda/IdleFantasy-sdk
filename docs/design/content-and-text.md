# Content and text

Game data loading and validation, text references and localization. Decisions:
[ADR 0002](../architecture/decisions/0002-content-model-layers-and-text.md).

> Status: draft. Written: tables, layers and manifests. To come: requirements, traits, text (`if-text`).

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
