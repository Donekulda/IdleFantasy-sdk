# Agent guidelines

Instructions for AI coding agents (and humans) working in the Idle Fantasy SDK.

## Language policy

- **Everything is written in English**: code, identifiers, comments, commit messages, issues, pull requests and
  documentation. This is a public open source project.
- Player-facing text belongs in localization tables, never in code or docs; English is the source language.

## Project orientation

- Start with [`docs/CONCEPT.md`](docs/CONCEPT.md); navigate the docs top-down through `index.toml` files.
- The SDK owns game rules and state. It contains no rendering, audio, input, notifications, file or database
  access, networking or wall-clock reads; those belong to clients and reach the SDK through injected ports.
- Keep every `.md` under `docs/` listed in the `index.toml` of its folder.
- Behaviour-preserving cleanup follows [`docs/process/simplification.md`](docs/process/simplification.md):
  `simplify/<topic>` branches, design docs checked before deleting code that does nothing, uncertain items listed
  for the reviewer.

## Core principle: stability and performance

- **Stability and performance come first.** The SDK must be stable and as fast as possible, so that it needs as
  little energy (CPU time, memory, battery) as possible. Prefer simple, predictable algorithms, avoid needless
  allocations and per-tick work, and compute in closed form instead of simulating step by step where the result is
  the same.
- **Offer cheaper alternatives for expensive features.** When a feature that is computationally expensive by design
  is being added, do not just implement it. First propose to the user several alternative approaches that achieve
  the same or a very similar result more cheaply (e.g. approximation, caching, precomputation, event-driven updates
  instead of polling, lower update frequency), with their trade-offs, and let the user choose.

## The Android reference

- The Android app ([IdleFantasy-android](https://github.com/Donekulda/IdleFantasy-android)) is a **tested
  reference baseline, not a specification** ([ADR 0001](docs/architecture/decisions/0001-android-as-reference.md)).
  Use it to get a proven structure and rules, but do not let it limit the SDK: adapting or reinterpreting it is
  allowed whenever there is a reason, and the reason is written down.
- **Proposal first.** Before designing SDK code modelled on Android code or data, write a proposal in
  `docs/proposals/<domain>/` following [`docs/process/proposal-workflow.md`](docs/process/proposal-workflow.md)
  and [`docs/proposals/template.md`](docs/proposals/template.md). A proposal contains only the origin
  description and the proposed SDK replacement — no implementation.
- Cite Android sources as paths relative to the Android repository root with line numbers, and record the analysed
  commit in the proposal's `reference` field.
- **Never delete proposals.** Change their `decision`, append to the decision log, or supersede them with a new one.
- When a proposal is implemented, set `decision = "implemented"`, link the SDK module, and describe the resulting
  rules in `docs/domains/<domain>/rules.md`.
