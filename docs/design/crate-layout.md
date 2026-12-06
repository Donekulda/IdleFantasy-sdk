# Crate layout

Workspace crates and module map.

> Status: planned - to be written. The workspace shape below is decided (2026-12-06); the full module map still has to be
> written from the draft in the desktop repository (`docs/sdk/crate-layout.md`).

## Decided

The SDK is a Cargo workspace. The root package `sdk` (`src/lib.rs`) is a thin facade that re-exports the member crates, so
clients depend on `sdk` alone. The code lives in `crates/`: `if-content` (static game data: types, loading, validation) and
`if-core` (pure rules); `if-text`, `if-save` and `if-ffi` are planned. The dependency direction is
`if-ffi -> sdk -> if-save -> if-core -> if-content`, enforced by the compiler.

## To do

- **Analyse the workspace against a single crate with modules.** Write down the pros and cons and decide whether to keep
  the split. Points to cover: the compiler-enforced dependency direction; reusing `if-content` alone (validators,
  translation tools); keeping `uniffi` (`if-ffi`) and legacy-format code (`if-save`) out of other builds; incremental build
  times; the cost of the extra boundaries while only two crates exist (public API surface, version and manifest upkeep,
  cross-crate refactors); and whether one-crate-per-domain was rightly rejected. The outcome becomes a short ADR.
