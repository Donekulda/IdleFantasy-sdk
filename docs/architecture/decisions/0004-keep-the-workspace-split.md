# ADR 0004: Keep the workspace split

> Status: accepted (2026-12-06).

## Context

The SDK is a Cargo workspace with a facade package (`sdk`) over `if-content` (static data, loading, validation) and
`if-core` (pure rules); `if-text`, `if-save` and `if-ffi` are planned. With only two crates, a single crate with modules
was raised as the simpler alternative. The full analysis, with the arguments for and against, is in the
[crate layout design](../../design/crate-layout.md).

## Decision

Keep the workspace. Reasons, in order of weight: the compiler enforces the dependency direction; `if-content` is reusable
alone (validators, translation and mod tools); `uniffi` and legacy-format code stay out of builds that do not need them; the
content schema and the rules API stay separate contracts. Domains stay modules, not crates. New crates are created when their
first real code arrives, not in advance.

## Consequences

- More `pub` surface and manifest upkeep than one crate; accepted.
- The facade `sdk` stays the only dependency of clients.
- Release builds may need `#[inline]` on hot rules or thin LTO.
- Revisit if no build ever uses `if-content` without `if-core` once `if-save` exists.
