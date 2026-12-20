# ADR 0012: Content patches and build parameters

> Status: proposed (2026-12-19). Extends [ADR 0011](0011-content-packs.md) and supersedes its "merge stays
> whole-entry" clause. Nothing here is built yet; see *Consequences*.

## Context

Under ADR 0011, a later pack can only replace a whole entry, remove it with `null`, or empty a table with
`replace_paths`. A mod that wants to raise one number, add a tag, or take one drop out of a loot table must copy
the whole entry. That copy silently drops every later change the base makes to the entry, and two mods that touch
the same entry overwrite each other.

Mods also have no way to react to the content they are loaded with. A mod written for `android_base` cannot say
"do this only if `android_base` is loaded" or "if my change to `iron_ore` found nothing to change, do something
else". So mods either break against other bases or ship one variant per base.

## Decision

### Overwrite or patch

- **An entry is a whole-entry overwrite by default**, as in ADR 0011: a later pack wins, and `"id": null` removes
  the entry.
- **A patch is marked explicitly** with `$add` and `$remove` blocks instead of entry fields:

  ```json
  "android_base:iron_ore": {
    "$add":    { "xp_per_ore": 5, "tags": ["rare"] },
    "$remove": { "tags": ["common"], "loot_table": ["copper_ore"] }
  }
  ```

- **What "add" and "remove" mean depends on the field kind:**

  | Field kind | `$add` | `$remove` |
  | --- | --- | --- |
  | number | adds the value | subtracts the value |
  | list, tag set | appends elements | removes elements |
  | map (materials, requirements) | adds keys; a number under an existing key is added to | removes keys |
  | text, enum, single ID | error: these are overwritten only | error |

- **Reserved IDs** ([ADR 0011](0011-content-packs.md)) are patched like any entry: a patch on a bare reserved key
  changes the shared entry.

### Every patch names its base or may fail

- **The pack index sets a default base** for all of the pack's patches:

  ```toml
  [patches]
  base = "android_base"
  ```

- **A patch may override it** with `$base`, or declare `$may_fail: true`. A patch with neither a base nor
  `$may_fail` is a load error.
- **Missing targets:**
  - The base pack is loaded but the target entry or field is missing: a load error, because the mod is wrong.
  - The base pack is not loaded, or the patch has `$may_fail`: the patch is skipped and the skip is recorded.

### Build order

Loading runs in four steps, each once:

1. Overwrites and removals without conditions, in pack order; the last one wins.
2. Patches without conditions, in pack order, on top of the result. A later overwrite therefore never erases an
   earlier pack's addition. Each outcome is recorded.
3. Build parameters are evaluated (below). They read the loaded packs, the entries after steps 1 and 2, and the
   outcomes recorded so far.
4. Entries and patches gated by `$if` are applied in the same way: overwrites first, then patches. Their outcomes
   are recorded, but they do not feed back into parameters, so there is no looping.

### The resolution record

- Loading produces one structured record, `Content::resolutions()`. Each entry holds the pack, file and target,
  the kind (overwrite, add, remove), and the outcome: applied, new entry (an overwrite with nothing under it),
  skipped because the target is missing, or skipped because the base is not loaded.
- Hosts and mod tools read it; build parameters (below) read it too.

### Build parameters

- A pack declares named parameters in `data/<ns>/defines/params.json`. They are evaluated once, at build time,
  and cost nothing at runtime.
- **Booleans** test: is pack X loaded, does entry Y exist, did patch Z apply. They combine with the requirement
  operators (`and`, `or`, `not`, `nand`, `nor`, `xor`, `at_least`, `at_most`).
- **Numbers** use the existing `Num` expressions over variables and booleans, for example "2 if X is loaded,
  else 1".
- Entries and patches are gated with `"$if": "<param>"`, and values read a parameter with `{"param": "<name>"}`.
- A pack's own parameters are bare. It reads another pack's parameters in full form (`other_mod:has_iron`),
  read-only, and only from packs that load before it.

### Build cache

- Per-pack `.ifpack` bundles (ADR 0011) stay per pack. They hold the raw entries, patches and parameters, so mods
  stay composable.
- A **selection cache** holds the result of one selection: the merged content and the resolution record. It is
  keyed by a hash of the selected packs, their order and their sources (`.build/<hash>.ifset`). A stale or invalid
  selection cache falls back to building from the bundles or JSON.

## Consequences

- Mods change single fields without copying entries, and several mods can change the same entry.
- Mods adapt to the packs they are loaded with instead of shipping one variant per base.
- The loader gains a patch pass, a parameter evaluator and the resolution record. Patches and parameters are
  evaluated once per build, and a cached selection skips them entirely, so the runtime cost stays zero.
- The schema needs a field-kind description for every patchable field. Fields whose kind is text, enum or a
  single ID reject `$add` and `$remove`.
- Implementation waits for PR A (content packs) to merge and lands in its own PR.
