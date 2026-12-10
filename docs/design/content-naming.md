# Content naming

How names are written in content (JSON tables, variables, curves, ids) and how they map to code. Decided on 2026-12-10 while grilling
the Phase 3 open questions (desktop `docs/sdk/open-decisions.md`, Q34). Terms come from the [glossary](../domains/glossary.md).

> Status: draft. The rules are decided; the validator check is a todo (Phase 3).

## Rules

1. **`snake_case` everywhere in content**: ids, keys, field names, enum values, variable and curve names (`chaos_intervention`,
   `elder_isle`, `offline_efficiency`). Code keeps Rust style (`PascalCase` types and variants, `snake_case` fields); serde maps a variant
   `EffectActive` to `effect_active`. The two spellings of one name are the same name, not an inconsistency.
2. **Lists are plural, single values singular**: `except: [...]`, `kinds: [...]`, `effect: "..."`. A field that can hold one or many is
   always a list.
3. **Numbers carry their unit** when they have one: `_seconds`, `_minutes`, `_pct` (percent), `_per_frame`; a ratio in `[0, 1]` needs no
   suffix (`chance`, `offline_efficiency`). Durations prefer the `ContentDuration` object (`{ "minutes": 60 }`) over a suffixed number.
4. **Booleans read as yes/no**: `_enabled`, `is_`, `has_`, or an adjective (`overridable`, `exclusive`).
5. **Code names equal glossary terms**: a concept has one name in the glossary, in code and in content; names under _Avoid_ are not used
   (for example `deny`, never `forbid`; `chaos_intervention`, never `luck_intervention`).
6. **References**: a numeric field may hold `{ "var": "name" }` (variables may point to variables, no arithmetic,
   [`core/modifier-activation`](../proposals/core/modifier-activation.md) M11). An id is a plain string typed by its field; a field that
   can name several kinds writes `table:key`.

## Known slips

- `seasonal_events.json`: one event writes `expedition_dungeon_key` (single) while the others write `expedition_dungeon_keys` (list); the
  schema accepts both (`crates/if-content/src/schema/seasonal.rs:29-32`). Rule 2 makes the list the only form; fixing it is a content and
  schema change for its own branch.

## Enforcement

- Todo: a validator rule that rejects content keys and ids that are not `snake_case`, and a review check against rules 2-5 when a table
  is added (the content reference lists every field, so the check can run over it).
