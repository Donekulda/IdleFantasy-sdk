# Crate layout

Workspace crates and module map.

> Status: draft. The workspace shape and the decision to keep it are recorded below; the full module map still has to be
> written from the draft in the desktop repository (`docs/sdk/crate-layout.md`).

## Decided

The SDK is a Cargo workspace. The root package `sdk` (`src/lib.rs`) is a thin facade that re-exports the member crates, so
clients depend on `sdk` alone. The code lives in `crates/`: `if-content` (static game data: types, loading, validation) and
`if-core` (pure rules); `if-text`, `if-save` and `if-ffi` are planned. The dependency direction is
`if-ffi -> sdk -> if-save -> if-core -> if-content`, enforced by the compiler.

## Workspace or one crate with modules

Question (open since 2026-12-06): is the split worth it while only two crates exist (about 5 000 lines in `if-content`,
about 3 000 in `if-core`)? Decision: **keep the workspace**, recorded in
[ADR 0004](../architecture/decisions/0004-keep-the-workspace-split.md).

### Presentation in points

**1. What it is**
- The SDK is one Cargo workspace; clients depend on one facade crate, `sdk`.
- Code lives in `crates/`: `if-content` (data), `if-core` (rules); `if-text`, `if-save`, `if-ffi` are planned.
- Direction: `if-ffi -> sdk -> if-save -> if-core -> if-content`. No cycles; nothing depends on `if-ffi`.

**2. The question**
- Two crates, about 8 000 lines: is a workspace worth it, or should it be one crate with modules?

**3. Why keep the split**
- The compiler enforces the layering; a single crate relies on convention.
- `if-content` stands alone: validators, loaders and mod tools skip the simulators. It needs only `serde`, `serde_json`, `thiserror`.
- `uniffi` and the legacy Android formats stay out of builds that do not need them.
- Two contracts stay visible: the content schema (data, mod authors) and the rules API (code, clients).
- Faster rebuilds and a quick `cargo test -p if-content` loop. Today the difference is under a second, so this is a future gain.

**4. What it costs**
- More `pub` surface: everything `if-core` needs from `if-content` must be public.
- A manifest, a version and a workspace entry for every crate.
- Moving types across crates is harder; orphan rules decide where some `impl` blocks live.
- Two of five planned crates have no code yet.
- Cross-crate calls need `#[inline]` or thin LTO on hot rules.

**5. What we rejected**
- One crate for everything: loses enforced layering and standalone content tooling.
- One crate per domain: the modifier stack spans all domains, so the crates would form a web. Domains are modules.

**6. Decision ([ADR 0004](../architecture/decisions/0004-keep-the-workspace-split.md))**
- Keep the workspace; the facade `sdk` stays the only client dependency.
- Create `if-text`, `if-save` and `if-ffi` when their first real code arrives.
- Revisit if no build uses `if-content` without `if-core` once `if-save` exists.

### For the split

- **Enforced dependency direction.** `if-content` cannot call into rules, and `if-core` cannot reach a save format or FFI
  type; a violation fails to compile instead of surviving review. In a single crate the same rule is only a convention
  (`pub(crate)` and discipline) that erodes.
- **`if-content` is useful alone.** The validators, the loader and any translation or content-mod tool depend on the types
  and rules V00 to V25 without compiling the simulators. Its only dependencies are `serde`, `serde_json` and `thiserror`.
- **Heavy or risky dependencies stay out of other builds.** `uniffi` (`if-ffi`) and the legacy Android formats (`if-save`)
  would otherwise be compiled, versioned and audited for the desktop client, tests and tools that never use them. This is
  the strongest reason, and it only applies once those crates exist.
- **Separate public surfaces.** The content schema is a data contract with mod authors and the Android export; the rules API is
  a code contract with clients. Two crates make each surface explicit (`pub` in one is not automatically `pub` in the
  other).
- **Smaller incremental builds.** Editing a rule recompiles `if-core` only; editing a schema recompiles both. With the
  present sizes the measured difference is negligible (under a second either way), so this is a future benefit, not a
  current one.
- **Parallel compilation and test binaries** per crate, and `cargo test -p if-content` as a fast loop for data changes.

### Against the split

- **Public API pressure.** Anything `if-core` needs from `if-content` must be `pub`, including helpers that would otherwise be
  crate-private. Example: `gear_term` stays crate-private in `if-core`, but the equivalent in `if-content` would have to be public.
  The facade (`sdk`) then re-exports a wider surface than a single crate would expose.
- **Manifest and version upkeep.** Each crate has a manifest, a version and a `workspace.dependencies` entry; with two crates this
  is small but it is overhead on every addition.
- **Cross-crate refactors cost more.** Moving a type between crates changes paths for every user, and orphan rules forbid
  implementing a foreign trait on a foreign type, so some `impl` blocks must live next to the type (for example formatting or
  conversion helpers for content types cannot sit in `if-core`).
- **No benefit today for two of the five planned crates.** `if-text`, `if-save` and `if-ffi` do not exist yet; the
  boundaries they justify are not tested by real code.
- **Generic code and inlining.** Cross-crate calls are not inlined without `#[inline]` or LTO. The rules are small, hot
  functions (`xp_for_level`, `scale_fraction`), so release builds should use `lto = "thin"` or the functions need `#[inline]`.

### One crate per domain: rejected

Skills, combat, economy and the rest share state and the modifier stack heavily (`modifiers` reads equipment, prestige,
heirlooms and sets in one composition). Domain crates would either depend on each other in a cycle-prone web or on a large
shared crate, and every cross-domain feature (set bonuses, tool efficiency, prestige effects) would span crates. Domains are
modules, as in the module map above.

### Consequences

- Keep `if-content` and `if-core` separate. Add `if-text`, `if-save` and `if-ffi` only when their first real code arrives (a
  crate without code is not created in advance).
- Do not merge the facade into `if-core`: clients keep depending on `sdk` alone.
- Revisit if, after `if-save` exists, no tool or build ever uses `if-content` without `if-core`, and the extra public surface
  is still causing friction.
- Keep functions on hot paths `#[inline]` where a profile shows a gap, or enable thin LTO for release builds.
