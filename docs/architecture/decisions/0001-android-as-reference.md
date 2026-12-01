# ADR 0001: The Android game is a reference, not a specification

> Status: draft.

## Context

The Android Idle Fantasy app ([IdleFantasy-android](https://github.com/Donekulda/IdleFantasy-android)) is a
complete, played and debugged implementation of the game: its formulas, simulators, content JSON and edge-case
fixes encode a lot of tested knowledge. The SDK is meant to give Idle Fantasy games a standard, engine-independent
core, and the Android app is the natural template for it.

Copying it 1:1 would also copy its limits: Android-specific architecture (repositories, ViewModels, Room,
alarms), stringly-typed data and design choices that only make sense on one platform. Different authors building
on the SDK may also want a larger or looser interpretation of the game.

## Decision

- The Android app is used as a **reference baseline**: a known-good starting point for structure, rules and data.
- The SDK is **not bound** to it. Every borrowed piece is classified by fidelity — `faithful`, `adapted`,
  `reinterpreted` or `not-adopted` — and deviations are allowed whenever authors have a reason.
- Every borrowed piece is documented **before** it is designed, as a proposal in `docs/proposals/` with its
  origin (file, line, analysed commit) and the proposed SDK replacement. The proposal is the paper trail for a
  potential integration back into the Android app (replacing its original code with the SDK).
- Rules that end up in the SDK are described in `docs/domains/*/rules.md` on their own terms; parity with Android
  is a property recorded there, not a requirement.

## Consequences

- Integration into the Android app stays possible: for each replaced unit there is a record of what it
  replaces and how it differs.
- Authors keep freedom to diverge; divergence is cheap as long as it is written down.
- Proposals add documentation work up front; they are deliberately short and template-driven.
