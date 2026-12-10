# Proposal: Content reference (generated schema and description of all content)

- **Decision:** accepted
- **Fidelity:** reinterpreted
- **Reference:** IdleFantasy-android @ `acb5e30` (the commit used by `core/content-types.md`; no Android code is analysed here)

## Origin

- **Source:** none. There is no Android original: Android documents its content only implicitly, through the
  `@Serializable` Kotlin classes in `app/src/main/kotlin/com/fantasyidler/data/json/*.kt` (no descriptions, no
  schema export) and the JSON assets in `app/src/main/assets/data/`. This is **tooling for the SDK itself**, so the
  fidelity is `reinterpreted` and the origin below is the SDK starting point.
- **Kind:** tooling (documentation / schema generation) over JSON content.
- **Purpose:** authors and mod authors can see every usable content table, type, field, variable, object and part
  with a description, so they build models and mods more easily. Every value the code parses from JSON gets a
  description.
- **SDK starting point (today):**
  - `crates/if-content` depends only on `serde`, `serde_json` and `thiserror` (`Cargo.toml`), has the features
    `embedded-content` (default) and `fs`, and is IO-free (file access only through `ContentSource`;
    `DirSource` is behind `fs`).
  - 43 tables are listed in `src/table.rs` (`Table::ALL`, with `Table::name()` and `Table::shape()`: `File`,
    `KeyedList`, `List`, `Family`, `Single`). Their types live in `src/schema/*.rs` (`combat`, `economy`, `modifiers`,
    `quests`, `registry`, `seasonal`, `sets`, `skills`, `world`) and derive serde.
  - Custom (de)serialisation, which a derive cannot see: `Requirement` (`src/requirement.rs:270` Deserialize,
    `:345` Serialize), `KeyMap<K, V>` (`src/key_map.rs:76`, `:82`), `Traits` (`src/traits.rs:112`, `:130`),
    `Table` (`src/table.rs:255`, `:261`), and the raw conversion of gear modifiers in `src/schema/modifiers.rs`.
  - Legacy folding (Android-shaped keys accepted and folded into the new shape) is in `src/legacy.rs`.
  - Layers: base content plus mods, each with an optional `layer.json` manifest (`name`, `version`,
    `content_version`, `ignore`; `src/layer.rs:45-52`). Unknown keys are ignored.
  - Documentation today: roughly 19% of the 568 public content fields carry a `///` comment (about 109 documented,
    about 460 not). The count is a rough heuristic (`unverified` as an exact number).
- **Behaviour:** none to port. Today an author learns the schema by reading Rust source, or other JSON.
- **Inputs / data:** the Rust types above, `content/**` (the base layer), mod layers.
- **State & side effects:** none at runtime.
- **Callers:** none. Consumers are people and editors.
- **Platform coupling:** none.

## Proposal

- **Target:** `crates/if-content`, new module `reference` (structured data and Markdown renderer, IO-free), plus an
  example `crates/if-content/examples/reference.rs` behind the `fs` feature that writes files. Output committed
  under `docs/reference/`.

### Replaces

- **Adoption step:** n/a. Nothing in the Android adoption path (`docs/sdk/bindings.md`, steps 1-4) is replaced.
  The reference is a dev-time artefact and is not exposed through `if-ffi` (it may be later, if a mod editor in a
  client wants it; out of scope here).
- **Removed from Android:** nothing.
- **Stays in Android:** everything. Android authors consume the generated reference (read-only) when they write
  or edit JSON that the SDK will load. Android needs no rewiring and no new dependency.
- **Kotlin-facing surface:** none.
- **Call-site changes:** none.
- **Behaviour change for players:** none.
- **Data migration:** none. No save fields, no Room impact, no `import_android_export` involvement.

### Mechanism

Descriptions come from the `///` doc comments on the Rust types. A `schemars`-style derive reads them and emits
a standard JSON Schema (draft 2020-12 or whatever the vetted version emits), so editors (VS Code and others) give
authors autocomplete and hover text for free through `$schema` / a settings mapping.

- **New dependency, must pass dependency vetting first** (follow the dependency-vetting rule): open the upstream
  project's own documentation and repository, use its published install command, check the current version and
  its licence, maintenance state and transitive dependencies. Candidate: `schemars`. No version or feature set is
  stated here because it is `unverified` (not vetted in this proposal). The dependency is optional and
  dev-time: behind a feature (name provisional: `reference`), not part of the default build, never reaching
  `if-ffi` or the mobile binaries.
- **Hand-written schemas** for the types whose JSON shape is produced by custom code: `Requirement` (string /
  object / combinator forms), `GearModifier` (raw form converted in `schema/modifiers.rs`), `KeyMap` (JSON object
  with typed keys: a map schema with `propertyNames`), `Traits` (list of tags validated against `TRAIT_TAGS`), and
  `Table`. For these the description is written next to the hand-written implementation and covered by the same
  drift test.
- **Fallback if vetting fails:** an in-house `Describe` trait with a declarative macro that records field name,
  type, doc text and attributes while defining the struct. It would yield the same `Reference` data and a
  hand-built JSON Schema writer. Cost: macro maintenance and doc text duplicated in macro input instead of `///`
  (unless the macro captures `#[doc]` attributes, which it can).
- **Rejected:** descriptions in a separate data file keyed by field path. It drifts from the code (a renamed field
  silently loses its text) and doubles the places an author must edit.

### What is generated

1. **Static part** (from the types): every table, type and field with description, unit and allowed values.
   Output as Markdown and as JSON Schema files.
2. **Dynamic part** (from the loaded content, mods included): what is actually defined: global variables
   (`variables.json`), curves (`curves.json`), activation stages, modifier kinds, tags, currencies, sigils. Each
   entry carries its own author-facing `doc` field in the content (see *Naming*), so the table definitions introduced by
   `core/modifier-activation.md`, `core/currencies.md` and `core/sockets-and-sigils.md` make `doc`
   required on every entry (an entry with a missing `doc` is a validation issue, not a silent default).
   `core/modifier-activation.md`, `variables.json` and `curves.json` do not exist in the repository at the time of
   writing (`unverified`; names as given by the authors).

### Shape

```rust
/// Everything an author can use. Static part is built from the types, dynamic part from a loaded `Content`.
pub struct Reference {
    pub content_version: Option<u32>,
    pub tables: Vec<TableDoc>,       // static, one per `Table`, in `Table::ALL` order
    pub types: Vec<TypeDoc>,         // static, every struct/enum reachable from a table, sorted by name
    pub defined: DefinedContent,     // dynamic
}

pub struct TableDoc {
    pub name: &'static str,          // Table::name()
    pub shape: ShapeDoc,             // file or folder, File | KeyedList | List | Family | Single
    pub path: String,                // Shape::path()
    pub entry_type: String,          // TypeDoc name
    pub doc: String,
}

pub struct TypeDoc {
    pub name: String,
    pub doc: String,
    pub kind: TypeKind,              // Struct { fields } | Enum { variants } | Alias | Custom
}

/// One field entry. This is the exact shape of a field in the reference.
pub struct FieldDoc {
    pub name: String,                // JSON key, after serde rename
    pub ty: TypeRef,                 // primitive | type name | list | map<key, value> | optional
    pub required: bool,
    pub doc: String,                 // from `///`; never empty once the field is out of the baseline
    pub unit: Option<String>,        // "seconds", "ticks", "percent", "xp", "coins" ...
    pub default: Option<serde_json::Value>,
    pub allowed: Option<Allowed>,    // Enum(Vec<String>) | Range { min, max } | Reference { table: Table } | Pattern(String)
    pub since: Option<String>,       // content_version or SDK version in which the field appeared
    pub layer: LayerScope,           // Base | Any (fields a mod may set); see "Layers" below
}

pub struct DefinedContent {
    pub variables: Vec<DefinedEntry>,
    pub curves: Vec<DefinedEntry>,
    pub activation_stages: Vec<DefinedEntry>,
    pub modifier_kinds: Vec<DefinedEntry>,
    pub tags: Vec<DefinedEntry>,
    pub currencies: Vec<DefinedEntry>,
    pub sigils: Vec<DefinedEntry>,
}

pub struct DefinedEntry {
    pub key: String,
    pub doc: String,                 // the entry's own `doc` field
    pub layer: String,               // name of the layer that defined (or last overrode) it
    pub overrides: Vec<String>,      // earlier layers it replaced
}

impl Content {
    /// Name provisional. Cheap to call once; never on a hot path.
    pub fn reference(&self) -> Reference { todo!() }
}
impl Reference {
    pub fn static_part() -> Reference { todo!() }   // types only, no content needed
    pub fn to_markdown(&self) -> String { todo!() } // one file per table plus an index page
    pub fn json_schemas(&self) -> Vec<(String, serde_json::Value)> { todo!() } // file name -> schema
}
```

`unit`, `allowed`, `since` and the field `description` come from doc comments plus lightweight attributes or a
structured doc convention. The convention is open (see Open questions): for example doc lines `Unit: seconds.` /
`Since: 3.` parsed by the generator, or `#[schemars(extend(...))]` attributes. Required properties: the
mechanism must keep one source of truth (the doc comment) and must not require a second description anywhere.

### Proposed file layout

```text
crates/if-content/
  Cargo.toml                       # optional feature `reference` (schema derive), example needs `fs`
  src/reference/mod.rs             # Reference, TableDoc, TypeDoc, FieldDoc, DefinedContent
  src/reference/markdown.rs        # renderer
  src/reference/schema.rs          # hand-written schemas: Requirement, GearModifier, KeyMap, Traits, Table
  examples/reference.rs            # `cargo run -p if-content --example reference --features fs,reference -- <out dir>`
  tests/reference.rs               # drift + coverage tests
  tests/undocumented.baseline      # ratchet list (see Enforcement)
docs/reference/                    # committed output (listed in its index.toml)
  index.md                         # table list, how to use the schemas in an editor
  tables/<table>.md                # one page per Table
  types.md                         # shared types (Requirement, GearModifier, Traits, ...)
  defined.md                       # dynamic part for the base content
  schema/<table>.schema.json       # JSON Schema per table file
  schema/layer.schema.json         # layer.json manifest
```

### Layers and mods in the dynamic part

- The static part is layer-independent: a mod follows the same schema as the base layer.
- The dynamic part lists every defined entry once, with the layer that owns it. When a mod overrides a base entry
  (same key), the entry shows the winning layer's description and lists the replaced layers in `overrides`.
  When a mod adds a new variable, curve, tag, currency or sigil, it appears under the mod's name.
- `Content::reference()` works on any loaded `Content` (base only or base plus mods), so a mod author runs the
  example against their own mod directory and gets a `defined.md` that includes the base entries plus their own.
  The committed `docs/reference/` covers the base layer only.
- Layer metadata (`name`, `version`, `content_version` from `LayerInfo`) is printed in the header of
  `defined.md`.
- `FieldDoc.layer` states whether a field may be set by mods (`Any`) or only the base layer (`Base`); the second
  value is only needed if some field is ever restricted, and is otherwise `Any` (`unverified` that restricted
  fields exist today).

### Engine integration

n/a. No commands, events or views. The reference is not part of `Engine`.

### Content

No change to the content schema, with one requirement on **new** tables: every entry of the new dynamic tables
(variables, curves, activation stages, modifier kinds, tags, currencies, sigils) carries a required `doc`.
Existing tables keep their shape; documentation is backfilled as doc comments (see Enforcement).

### Naming: `doc` and `description` (decided 2026-12-07)

Two different things must never share a name:

- **`doc`**: author-facing documentation, plain English, written in the content entry (or taken from a `///` comment for the
  static part). It is required on every entry of the new dynamic tables, appears in the generated reference, is never shown to
  players and is never a localisation key.
- **`description` / `desc_key`**: player-facing text, always a **text key** into the localisation tables (ADR 0002), shown in the
  game UI (for example a sigil's tooltip or a modifier line in the Bonuses screen).

Validator rule **V55** (error): an entry of `currencies.json`, a shop or offer of `shops.json`, or an entry of `sigils.json` has no
`doc` (V53 in `core/modifier-activation.md` is the same rule for `variables.json` and `curves.json`).

### Determinism & time

Generation is deterministic: types in `Table::ALL` order, other items sorted by name, entries by key, no timestamps
in the output (the commit is the version), no RNG, no clock. This is what makes the stale-file check reliable.

### Text

The reference is author-facing English documentation, not player text; it uses no localisation keys. `doc`
fields on dynamic entries are author documentation and are not shown to players. Player-facing names stay text
references (see `docs/design/content-and-text.md`).

### Persistence

None. No save fields; Android saves are unaffected.

### Enforcement (ratchet)

- A test walks the generated static part and fails when a content field, type or enum variant has an empty
  description.
- Today about 460 fields are undocumented, so the test compares against `tests/undocumented.baseline`: a sorted
  list of `Type.field` paths. The test fails when
  - an undocumented field is **not** in the baseline (new code must be documented from birth), or
  - a baseline entry is now documented (the baseline must shrink in the same commit; it can never grow).
- Backfilling is done domain by domain. Descriptions are drafted from the Android code and surrounding context and
  **reviewed by a person**; an agent must not invent descriptions where the meaning is not traceable. Where
  meaning is unclear the field stays in the baseline and the question goes to the authors.
- The dynamic part is checked the same way: a defined entry without `doc` is a validation issue (V55 below, V53 for variables and curves) in
  `Content::validate` for new tables (and fails the content tests for the base layer).

### Drift test and CI

- `tests/reference.rs` regenerates the reference into memory and compares it with the files committed under
  `docs/reference/`; a mismatch fails with the command that refreshes them.
- A second check validates every `content/**` file against its generated JSON Schema, so the schema and the real
  parser cannot disagree (`schema accepts what the loader accepts`, and a table of known-invalid samples is
  rejected). Hand-written schemas (`Requirement`, `GearModifier`, `KeyMap`, `Traits`) are the main target.
- CI runs the generator and fails when `git diff --exit-code docs/reference/` is not empty. The CI workflow change
  itself is not part of this proposal.

### Performance

Generation is a dev-time tool. It runs in the example and in tests, never in `Engine`, never on a tick or on the
FFI hot path. The schema derive is behind an optional feature, so default and mobile builds carry neither the
dependency nor the generated metadata (no binary-size or compile-time cost). `Content::reference()` allocates
freely and is called once per generation. The IO-free rule is kept: the library returns data, only the example
(with `fs`) writes files.

### Deviations

- Not applicable against Android in the usual sense (there is nothing to deviate from). Differences from the
  "obvious" approaches: no separate descriptions file (drift); no runtime generation inside the SDK (IO-free,
  performance); no hand-maintained Markdown reference.
- Android authors get a reference they did not have before; they must not treat it as describing Android's own
  loader (`ignoreUnknownKeys`, `coerceInputValues`; see `core/content-types.md`).

### Alternatives

- **In-house `Describe` trait + macro** (the fallback): no external dependency, full control of the output, but
  hand-built JSON Schema writer and macro upkeep.
- **Separate data file keyed by field path:** rejected (drift).
- **Description attributes instead of doc comments** (`#[describe("...")]`): works with any derive but hides the
  text from rustdoc and duplicates it.
- **Runtime reflection through serde** (e.g. a serializer that records the shape): captures no doc text; not
  enough.
- **Generating in a build script:** puts the work into every build and needs the fs; rejected in favour of an
  explicit example.
- **Exposing the reference through `if-ffi`** for an in-app mod editor: possible later; a later proposal.

### Parity tests

Reinterpreted, so these tests define the new behaviour (no Android tests apply):

1. Every table in `Table::ALL` has a `TableDoc` whose `path` equals `Table::shape().path()`.
2. For a sample type with a doc comment, unit and default, the `FieldDoc` carries exactly those values; a renamed
   (`#[serde(rename)]`) field appears under its JSON key.
3. Each hand-written schema (`Requirement`, `GearModifier`, `KeyMap`, `Traits`, `Table`) accepts every value found
   for it in `content/**` and rejects known-bad samples already used in `tests/requirements.rs`,
   `tests/gear_modifiers.rs`, `tests/tags.rs`.
4. Every `content/**` file validates against its generated schema.
5. Adding an undocumented field fails the ratchet; documenting a baseline field without shrinking the baseline
   fails it too.
6. A mod layer that overrides a base entry shows the mod as owner and the base in `overrides` (uses the fixtures
   of `tests/layers.rs`).
7. Two consecutive generations are byte-identical; the committed `docs/reference/` equals a fresh generation.

## Open questions

- Dependency vetting: is `schemars` (or another candidate) acceptable (licence, maintenance, transitive
  dependencies, how it handles `serde` attributes such as `flatten` and `untagged` used in the schema types)?
  Not verified here; it must be done from the upstream project's own docs before the first line of code. If
  rejected, switch to the `Describe` fallback.
- Convention for `unit`, `allowed` and `since`: doc-comment keywords or derive attributes?
- Whether `docs/design/content-and-text.md` and `docs/sdk/crate-layout.md` (desktop repo) should mention the
  reference tooling and the `reference` feature; this proposal does not edit them.
- `core/modifier-activation.md`, `core/currencies.md` and `core/sockets-and-sigils.md` carry the `doc` requirement (decided
  2026-12-07); `variables.json` and `curves.json` are not in the repository yet.
- Where `docs/reference/` is listed (a new `index.toml` in that folder, plus the parent) is for the implementing
  branch; this proposal registers nothing.
- Whether Android's own JSON (`app/src/main/assets/data/`) should get the same schema for editor support
  (`unverified` that it is wanted; no change to Android is proposed).
- Order of work: this unit comes first, on its own branch after the Phase 2 branch merges (before variables and
  curves, modifier activation, sockets and sigils, currencies and shops). No code belongs in the Phase 2 branch.
- Unverified facts: the exact count of public content fields and documented ones (568, about 109); the existing
  doc-comment style; that `schemars` handles the custom types without extra work; line numbers cited above were
  read at the time of writing in the SDK checkout and may move.

## Decision log

- `2026-12-07` — open: proposal written. Design points (derive-based schema from doc comments, static and dynamic
  parts, IO-free `Content::reference()` plus an `fs` example, ratchet baseline, committed `docs/reference/` with a
  CI staleness check, first in the order of work) were accepted by the authors on 2026-12-07; the proposal itself
  awaits a decision.
- `2026-12-07` — naming rule decided: `doc` is the author-facing field, `description`/`desc_key` stay player-facing text keys; `doc`
  required on the new dynamic tables (V53 variables and curves, V55 currencies, shops, offers and sigils).
- `2026-12-08` — accepted (pre-Phase 3 grilling): built first in the ADR 0005 order of work; vetting `schemars` (dependency-vetting
  skill) is the first step. Does not block Phase 3.
