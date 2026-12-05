# Design review: content model, layers, requirements and text

> Status: stable. Held 2026-12-04/05 between the author (Donekulda) and an AI agent, as a "grilling" interview: the
> agent asked questions in rounds, each with options, pros and cons and a recommendation; the author chose.
> The resulting decisions are in [ADR 0002](../../architecture/decisions/0002-content-model-layers-and-text.md).
> This record keeps what the ADR leaves out: the alternatives considered, where the author overruled the
> recommendation, and why. Read it before re-proposing an alternative listed here as rejected.

## Starting point

Roadmap phase 0 had been implemented (`if-content`: typed schema, `Content::validate()`, embedded content) in
parallel with the porting proposal [`content-types`](../../proposals/core/content-types.md), and the two disagreed
on seven points: table order, integer types, the XP table, the skill types, the loading port, strictness, and the
`Stock` type. The review started from those points and grew into the whole content design.

## Facts established during the review

All facts were checked against IdleFantasy-android at `acb5e303` or against the imported content.

| Fact | Source |
|---|---|
| `GameDataRepository` is injected into 53 files (31 ViewModels); 114 sites iterate its tables, 1 sorts on the same line | grep over `app/src/main/kotlin` |
| The only order-dependent game logic is `pets.values.firstOrNull { it.boostedSkill == skill }` (6 sites, e.g. `PlayerRepository.kt:1685`, `SkillsViewModel.kt:1130`); 9 skills have several pets (fishing: file order gives `tiny_templar`, alphabetical `snowhare`) | `pets.json`, grep |
| `trees` by `log_name` and `cooking` by `cooked_item` look order-based but the values are unique | `trees.json`, `recipes/cooking.json` |
| The skill pet rule is hardcoded: 1/1000 per frame (`SkillsViewModel.kt:1129-1132`), cooking excluded (raid-only), farming per harvest, 0 on Elder Isle (`PlayerRepository.kt:1683-1685`); the pet `source` field is English display text | Kotlin sources |
| All 27 top-level tables are authored in non-alphabetical order; sorting by level reproduces file order in only 4 of 22 tables; the order is part grouping, part appended history (`stone` after `runite`) | content analysis |
| RFC 8259 gives JSON object member order no meaning; arrays are ordered | JSON standard |
| The shipped content has no duplicate keys and no `null` in required fields | content analysis |
| `xp_table.json` is never loaded; `XpTable.kt` computes the curve from a formula (anchors "verified against IdleApes xp_table.json") | `XpTable.kt:5-33` |
| Android has no item registry (40 items exist only as string resources; `wheat` has no name at all) and hardcodes `Skills.ALL` (23 skills); `skills/*.json` covers 8 | validation run, `PlayerModels.kt:781` |
| Android coerces only explicit `null` and unknown enum values; missing required keys already fail there | proposal analysis |
| UniFFI maps Rust unsigned integers to Kotlin `UInt`/`ULong`; on the JVM `UInt` is a value class over `Int`, so converting costs nothing at runtime | UniFFI, Kotlin |
| Android text: 5,864 strings, 595 with placeholders (`%1$s`), 11 plurals, 23 locales; Czech has 1,453 strings marked untranslated; translators use a custom site that edits the XML and opens PRs | `res/values*/`, `TRANSLATING.md` |
| Fluent IDs allow letters, digits, `_` and `-` but no dots (dots mark attributes); `fluent-bundle`'s `add_resource` rejects duplicate IDs, `add_resource_overriding` lets the later win | Fluent spec, fluent-rs docs |
| Weblate supports Fluent since 4.8, monolingual, without a plural editor (translators write Fluent selectors) | Weblate docs |

## Questions and decisions

Legend: **Rec.** = the agent's recommendation, **Chosen** = the author's decision. Rows where the author chose
differently from the recommendation are marked ⚑.

### Order and storage

| # | Question | Options | Rec. | Chosen |
|---|---|---|---|---|
| Q1 | Table order: insertion-ordered or sorted? | A insertion-ordered `Table`; B `BTreeMap`; C sorted + `order` field | A | reopened as Q1a |
| Q1a ⚑ | Where does display order come from? | A JSON order in an ordered map; B sorted map, each screen sorts; C explicit order in data; D sorted map + captured `display_order` list; E no order in the SDK, clients own it | D | **E** |
| — | Requirements vs UI order | Requirements in SDK content, UI order in client assets | — | **yes** |
| Q2 (storage) | Map type once order is gone | A `BTreeMap`; B `HashMap`; C insertion-ordered | A | **A** |

Reasons given by the author for Q1a: game progression is expressed by relationships (what an entry requires and
what it unlocks), so order is irrelevant to logic; on-screen order is presentation, "what we want to pass to the
player", and separate from game logic. Rejected: D (captures accidental history as display order), A/C (put
presentation into SDK data), B (no reliable sort keys, 112 level ties in smithing).

### Numbers, XP table, skills, loading

| # | Question | Options | Rec. | Chosen |
|---|---|---|---|---|
| Q2 (ints) ⚑ | Signed or unsigned integers? | A signed everywhere (proposal); B unsigned core + FFI mirror structs; C unsigned, Kotlin handles `UInt` | A, then changed | **unsigned core, convert in the Kotlin wrapper** |
| Q3 | Source of the XP curve | A formula, file as fixture; B file in `Content`; C file as source | A | **A** ("make it the formula, it can be changed later") |
| Q3a | Keep `xp_table.json` as a fixture? | keep / delete | keep | **keep**, later moved to `fixtures/android/` (an unknown file in the base layer would be an error) |
| Q4/Q6 | Skill types | A two tables (Android); B one type with empty defaults; C one table, `Option<GatheringData>` | C | **C** |
| Q5/Q7 | Loading | A public `ContentSource` port + `fs` feature; B private trait; C embedded only | A | **A** |

Q2: the author argued that runtime conversion between unsigned and signed is negligible and that Android will
mostly present SDK results; the agent agreed that the cost is source-level friction during the transition, not
CPU, solvable once in the Kotlin wrapper, and changed its recommendation. Unsigned keeps "never negative" in the
type; differences need `saturating_sub`/`checked_sub`.

### Explicit relationships

| # | Question | Options | Rec. | Chosen |
|---|---|---|---|---|
| Q1b/Q5 | The skill-session pet | A source-side `skill_pets` table `{ pet, chance, per }`; B pet-side `drops_from`; C keep in code | A | **A** |
| Q1c/Q3 | Positional arrays (trainer ladder, prestige chains, room prices) | A `requires` for progressions, position for price lists; B explicit everywhere; C keep positions | A | **A** |
| Q10 ⚑ | Shape of `requires` | A single predecessor; B list of predecessors | A | **B** |
| Q21 ⚑ | Requirement format | A one JSON `requires` + one Rust type; B Rust type only; C per-table fields | A | **A, extended to boolean algebra** (AND, OR, NOT, NAND, NOR, XOR) "so we can make more nuanced requirements" |
| Q22 ⚑ | Expression syntax | A JSON tree; B infix string; C both | C | **A** |
| Q23 | `xor` with more than two operands | A exactly one; B odd parity; C binary only + `one_of` | A | **A** |
| Q24 | Threshold operator | A `at_least`/`at_most`; B none | A | **A** |
| Q25 | Explaining a lock | A `explain()` tree on request; B boolean only | A | **A** |
| Q26 | Cycle check | A positive references only (mutual exclusion via NOT allowed); B every reference; C none | A | **A** |
| Q27 | Requirement scope | A any table, one global graph; B same table only | A | **A** |

### Strictness, layers and mods

| # | Question | Options | Rec. | Chosen |
|---|---|---|---|---|
| Q6/Q8 ⚑ | Duplicate keys | A reject; B allow | A | **B, "but there needs to be some load order, so we can decide what overrides first"** |
| Q8a | Load order | A explicit ordered layer list, later wins; B priority numbers; C alphabetical | A | **A** |
| Q8b ⚑ | Duplicates inside one file | A allow + warn; B allow silently; C error, overrides only between layers | A | **C** |
| Q8c | Override granularity | A whole entry; B field merge; C replace + opt-in patch | A | **A** (patching can be added later) |
| Q8d | Removal | A `null` removes; B no removal | A | **A** |
| Q8e | When to validate | A merged result; B per layer | A | **A** |
| Q8f | Provenance | A layer index per entry; B none | A | **A** |
| Q8g | Same `name` twice in one layer | A error; B last file name wins | A | **A** |
| Q11 ⚑ | Fixed base layers | A `[base, sdk overlay]` fixed; B client provides all | A | **one base**: "the base and the SDK overlay are one and the same", Android will use this base too |
| Q12 | Partial mod layers | A partial allowed, base complete; B every layer complete | A | **A** ("allowed and wanted") |
| QG | Unknown `.json` in a mod layer | A error; B ignore | A | **A, plus a default ignore list and a mod-defined ignore list** |
| Q17 | Manifest | A `layer.json` (name, version, ignore), JSON; B `.contentignore`; C both | A | **A** |
| Q18 | Default ignores | A `.*`, `_*`, `layer.json`; B `.*`, `layer.json`; C longer list | A | **A** |
| Q28 | Content version | A in the base `layer.json`, saves record each layer; B Rust constant | A | **A** |

### Ownership and Android

| # | Question | Options | Rec. | Chosen |
|---|---|---|---|---|
| Q1d/Q4 | Ownership of `content/` | A identical copy + overlay; B SDK owns; C edit in place + ignore list | A | A, then **superseded by Q11: the SDK owns it (Q4′)** |
| Q9/Q9′ | Where SDK additions go | separate joined tables vs fields in place | — | **moot**: each domain proposal decides (QC) |
| Q15 ⚑ | Android data changes | A three-way diff pinned to `acb5e303`; B stop importing; C Android reads SDK files now | A | **B** |
| Q16 ⚑ | Format changes before adoption step 2 | A additive only; B free restructuring | A | **B** |
| QC | When to restructure | A per domain during phases 1-4; B all at once now | A | **A** |
| QD | Parity tests | A frozen Android fixtures; B live content | A | **A** |
| QE | `sync-content.sh` | A delete, record origin commit; B keep | A | **A** |

### Data-driven behaviour

| # | Question | Options | Rec. | Chosen |
|---|---|---|---|---|
| Q13 | Unlisted items | A items as data, skills/guilds in code; B all as data; C constant | A | see QA |
| Q13′ | Item registry form | A new categories in `items.json`; B a real item table; C constant | A | see QA |
| QA ⚑ | What becomes data | 1 items; 2 skills and guilds; 3 both | 3 | **3** — author: "bound with some code, thanks to tags and other params that the data contains, so we can easily expand those parts of the gameplay" |
| QB | Unknown tags | A closed set, error; B ignored; C warning | A | **A** |
| Q20 | Tag parameters | A `traits: { tag: { params } }`; B `tags` + flat `params`; C typed fields per table | A | **A** |
| Q29′ | Conventions for converted domains | `requires`, `traits`, keys once, no meaning in order | yes | **yes** |

### Text and localisation

The author asked what `if-text` is and whether CSV or other formats would fit; the formats were compared
(CSV: spreadsheet-friendly but no plurals, escaping and merge-conflict problems; Fluent: plurals and grammar per
language, new syntax; key-value JSON/TOML: plural rules by hand; PO: keyed by English source text; Android XML:
works with the existing site but platform-specific). Source and runtime formats can differ via a build step.

| # | Question | Options | Rec. | Chosen |
|---|---|---|---|---|
| Q30 | Display text in content | A keys only; B English kept as fallback | A | **A** |
| Q31 | Text ownership | A game text in SDK, UI text in clients; B all in SDK | A | **A** |
| Q32 | Source format | A Fluent, compiled; B CSV, compiled; C Android XML; D JSON/TOML | A | **A** |
| Q33 ⚑ | Translators' tool | A adapt the custom site; B Weblate; C PRs only (Weblate later) | C | **B** |
| Q34 ⚑ | Android translations | A re-runnable import, matching English only; B one-time import; C move translators now | A | **B** |
| Q35 | Untranslated strings | A omitted, "correct as-is" kept; B every key with marker | A | **A** |
| Q36 | Text IDs | A one message per object with attributes, glossary as terms; B flat IDs | A | **A** |
| Q37 | Placeholders | A mechanical `$arg1`, renamed per domain; B name all 595 now | A | **A** |
| Q38 | Text in mods | A same layer rules, new languages allowed; B add-only | A | **A** |
| Q39 ⚑ | Text validation | A errors; B warnings | A | **B** |
| Q40 | Import timing | A when `if-text` is built; B at adoption step 2; C now | A | **A** |
| Q41 | Report and CI | A errors and warnings separate, CI fails on base warnings; B warnings everywhere; C per-check levels | A | **A** |

## Process decisions

- Q14: one ADR (0002), the proposal's decision log (`adapted`), and the desktop docs fixed. Chosen **A**.
- Implementation split into branches: `feat/phase-0-content-crate` (merged as IdleFantasy-sdk#1),
  `feat/content-layers`, `feat/content-requirements`, then a CI workflow.

## Deferred

Weblate hosting; the client UI-order file format (phase 3); saves when data-driven skills change (phase 5); a
full satisfiability check of requirement expressions; evaluating requirements against player state (phase 3);
whether `TextKey` is a generated enum or a validated string.
