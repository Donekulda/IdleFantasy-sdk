# ADR 0011: Content packs

> Status: accepted (2026-12-13). Supersedes the layer, `layer.json`, `locales/` path and UI-text clauses of
> [ADR 0002](0002-content-model-layers-and-text.md) and extends [ADR 0006](0006-typed-ids.md) with namespaces.
> Implementation is phased; see *Consequences*. The "merge stays whole-entry" clause is superseded by
> [ADR 0012](0012-content-patches-and-build-parameters.md) (proposed).

## Context

`sdk/content/` held the Android game's JSON data as one unnamed base layer, with five table shapes and hard-coded
file names. That design had several limits:

- A host could not ship or select several named content sets.
- Two mods could not add entries without colliding on file names and keys.
- Every start parsed JSON.
- The rest of the Android game had no place in content: text in 23 languages, sprites and UI themes.

CK3 mods (`descriptor.mod`, `replace_path`, `00_` file ordering) and Minecraft data and resource packs
(`pack.mcmeta`, `data/<ns>/...`, `assets/<ns>/...`) solve the same problems and are familiar to modders.

## Decision

- **A content root is a folder of packs.** Each subfolder is one pack, and the folder name is its `id`. A host
  passes one or more roots (built-in packs, a user mods folder). A duplicate pack `id` across roots is an error.
- **Every pack declares itself in `content.index.toml`** (TOML because people edit it by hand; data stays JSON):
  `id`, `name`, `version`, `kind` (`base` | `mod`), `format = { min, max }`, `sdk`, `tags`, `picture`,
  `description`, `[[depends]]` (`id`, `optional`), `replace_paths` and `ignore`. `layer.json` and
  `content_version` are gone; `format` replaces the latter.
- **One base, then mods.** Exactly one base pack is active, and mods load over it in the order the host gives.
  With no host selection:
  - the base is the only non-`example` base found, or `example` if there is none;
  - two non-`example` bases are an error naming them;
  - mods are ordered by `depends`, then by `id`. A dependency cycle or a missing required dependency is an error.
- **The SDK owns discovery and loading; the host owns selection** (`PackSet::discover`, `PackSet::load`).
- **The SDK embeds the `example` pack.** It is a small, reference-closed sample of every table and the fallback
  base. It is replaced as base, never layered under another base.
- **`android_base` is one content pack among others.** It holds the Android game's content, converted once. The
  SDK's rules live in its code, not in this pack, and no SDK code depends on it; hosts ship and select it like
  any pack. Parts of it may later become the SDK's default base content; that is open and decided when the
  default content is designed. SDK tests use it as the tested Android baseline, and new rule tests prefer small
  fixtures.
- **Pack layout:**
  - `data/<ns>/<table>/*.json`: rule data, one folder per table.
  - `data/<ns>/defines/*.json`: singletons and constants.
  - `locales/<lang>/<ns>/<topic>.ftl`: text.
  - `assets/<ns>/{gfx,gui}/`: graphics and UI.
  - Any `.*` or `_*` path (such as `_dev/`) is ignored by the loader.
- **One table storage.** Every `.json` file in a table folder is an object `id -> entry`. Files merge in sorted
  file name order, so large tables are split into descriptively named files (equipment by slot, enemies by
  dungeon) and `00_`/`99_` prefixes order them. A duplicate id within one pack is an error. Ordered tables carry an
  explicit `order` field, with ties broken by id. The five old shapes (`File`, `KeyedList`, `List`, `Family`,
  `Single`) are gone.
- **Namespaced IDs.**
  - An ID is `namespace:key`. In a file, a bare key resolves to the namespace of the folder it is written in
    (`data/<ns>/...`).
  - The active base's namespace is the default and is stored bare. The base's `iron_ore` stays `iron_ore`, and
    every key the SDK itself names (`mining`, `combat`) works whatever base is loaded.
  - A mod therefore qualifies references to base entries (`android_base:iron_ore`). Its own entries are
    `mymod:iron_ore` and coexist with the base's.
  - **Reserved IDs** form a global range next to the per-pack ranges: the keys SDK code names (skills, combat
    guilds, `combat`, the unlisted items, and the variables and flags the SDK reads) are one explicit list in
    `if-content` (`is_reserved`). A bare reserved key stays bare in every pack, so `combat` in a mod is the SDK's
    `combat` and `mining` written in a mod's own folder overrides the shared `mining`. Packs supply and override
    the data behind reserved IDs but cannot add reserved IDs. When the SDK reserves a key later, bare uses of it
    become the shared entry; an entry written in full (`mymod:mining`) stays the pack's own, and validation warns
    that it shadows the reserved name.
- **Merge stays whole-entry.** A later pack wins, `"id": null` removes an entry, and `replace_paths` empties a
  table of earlier packs' entries before the pack's own files merge. `Content::origin` records the pack and file of
  every entry.
- **Text is Fluent per ADR 0002, now inside packs.** Data files hold no player-facing text. Messages live in
  `locales/<lang>/<ns>/` and are keyed by (namespace, message id), and packs merge per message. UI strings move
  into packs too, which supersedes ADR 0002's "UI text belongs to each client".
- **Graphics and UI belong in content.** The SDK catalogues assets (id, path, kind, whether they exist, whether
  references to them resolve) and never decodes them.
- **Content compiles to binary.** A validated pack compiles to `.build/<id>.ifpack`, an rkyv archive with
  `bytecheck` of the per-pack data (not the merged `Content`, so mods stay composable). The archive carries a
  header with the format version, the SDK schema version, the pack index and a hash of the sources. A stale or
  invalid bundle falls back to JSON. JSON and FTL are the only human-written source, and bundles are never
  committed.

## Consequences

- Phase 1 (PR A, done): the pack index, discovery and selection, the unified table storage with `defines` and
  `order`, namespaced IDs and `replace_paths`. `sdk/content/` holds exactly `example/` and `android_base/`, and
  `Content::embedded()` loads `example`. Hosts and tests that relied on Android data from `embedded()` load
  `android_base` from disk instead.
- Later phases: the asset catalog, Fluent loading and validation, the bundle and the `if-pack` CLI (PR B); the
  Android text, graphics and themes in `android_base`, and an inventory of Kotlin-hardcoded content (PR C); the
  desktop host (PR D).
- There are no saves yet, so neither the change of ID form nor the removal of `content_version` needs a
  migration.
- Pack authors must qualify cross-namespace references. A bare key that names another pack's entry is reported
  by validation like any unknown reference.
