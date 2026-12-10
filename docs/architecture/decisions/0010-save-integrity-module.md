# ADR 0010: Save integrity as one SDK module

> Status: accepted (2026-12-10). Design only: nothing here is built yet.

## Context

Android signs ironman saves and demotes an imported ironman save whose signature does not match (`PlayerRepository.kt:1916-1950`; the key
is public, so it is deterrence, not security). The clock check of ironman sessions (`clock_trust`, [ADR 0008](0008-game-clock-and-offline-settlement.md))
and a real-time stamp that moves backwards are the same kind of concern. The question was where the demotion lives: the Android wrapper,
the importer `import_android_export` (which exists only in docs), or nowhere. Android may also drift from the SDK while both are in use,
so a signature the SDK does not understand must not break an import.

## Decision

- Everything that judges whether a save can be trusted lives in one module, `integrity`, in `if-core`: the save signature check, the
  verdict `Verified | Unverified | Tampered`, the demotion rule (anything but `Verified` loses Ironman, with a notice) and the clock
  checks (`clock_trust`, a real-time stamp earlier than the last save).
- Every ingress calls it: native load, the Android import, later a server sync. The Android signature check is one replaceable verifier
  tested against fixtures; if it cannot verify a save, the verdict is `Unverified` and the import still succeeds without Ironman.
- `import_android_export` keeps its name: it names the format it reads, and the demotion is not part of it.
- A module, not a crate, until it needs dependencies of its own (a crypto crate, a server client); then it moves to a crate.
- The name is "integrity", not "anti-cheat": it also catches corrupted saves.

## Consequences

- The Android wrapper keeps its own signature check until the SDK owns persistence (adoption step 4), then drops it.
- Phase 7 (persistence and import) builds the verifier; Phase 3 only routes the backward-clock signal of ADR 0008 to the module.
- A future server or multiplayer host adds a verifier, not a second code path.
