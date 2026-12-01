# Proposal: <Android name>

> Copy this file to `docs/proposals/<domain>/<kebab-name>.md` and register it in that folder's `index.toml`
> (see [proposal workflow](../process/proposal-workflow.md)). Nothing in a proposal is implemented; it describes
> how the SDK would replace the Android original. Write "n/a — <reason>" instead of deleting a section.

- **Decision:** open
- **Fidelity:** faithful | adapted | reinterpreted | not-adopted
- **Reference:** IdleFantasy-android @ `<commit>`

## Origin

- **Source:** `app/src/main/kotlin/com/fantasyidler/<path>.kt:<line>` (+ further files, paths relative to the
  Android repository root)
- **Kind:** function | class | data model | JSON content | repository logic | ViewModel logic
- **Purpose:** one or two sentences on what it does for the player.
- **Behaviour:** step-by-step logic, including formulas (written out), constants, rounding, randomness (which RNG,
  which bounds) and edge cases. Mark anything not verified in code as `unverified`.
- **Inputs / data:** parameters, JSON files (`app/src/main/assets/data/...`) and model classes it reads.
- **State & side effects:** what it mutates or persists; events or notifications it triggers.
- **Callers:** who invokes it and when (UI action, worker, alarm, app start).
- **Platform coupling:** what is Android-specific (Context, Room, coroutines, WorkManager, time APIs).

## Proposal

- **Target:** crate and module in the SDK.
- **Replaces:** which Android parts this would replace on integration, and which stay in the client.
- **Shape:** Rust sketch of types and signatures — input structs instead of positional parameters, typed IDs,
  `Result` errors; no bodies beyond `todo!()`.
- **Engine integration:** commands that trigger it, events it emits, views clients read, state it touches.
- **Content:** data loaded by the SDK and whether its schema changes against the Android JSON.
- **Determinism & time:** where the seeded RNG and the current time come from; no global clock or RNG.
- **Text:** localization keys needed; the SDK returns text references, never strings.
- **Persistence:** new or changed save fields; impact on importing Android saves.
- **Deviations:** every intentional difference from Android, each with its reason.
- **Alternatives:** other interpretations the authors may prefer (looser or larger designs), briefly.
- **Parity tests:** concrete cases proving the chosen fidelity (inputs → expected outputs; statistical checks for
  random logic). For `reinterpreted`, the tests that define the new behaviour instead.

## Open questions

- Unclear behaviour, conflicts with SDK design documents, decisions the authors have to make.

## Decision log

- `<YYYY-MM-DD>` — open: proposal written.
