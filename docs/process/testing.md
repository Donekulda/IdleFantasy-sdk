# Testing

How the SDK is tested: exact and statistical parity with the Android reference, property and scenario tests, the
checks that keep the SDK deterministic and its docs navigable, and the continuous integration that runs them all.

> Status: draft. Statistical parity (Phase 4), scenario and golden-save tests (Phases 5 and 7) are described as the
> convention to follow; no such tests exist yet.

## Kinds of tests

| Kind | What it proves | Where it lives today | Run by |
| --- | --- | --- | --- |
| Unit | One function or type behaves as documented | `#[cfg(test)]` modules next to the code | `cargo test` |
| Exact parity | A pure rule gives the identical number the Kotlin code gives | `crates/if-core/tests/android_parity.rs`, `heirloom_tool.rs`, `prestige_boosts.rs`, `tower.rs`, `sigil_scaled_qty.rs` | `cargo test` |
| Content | Content loads, layers merge and every validation rule fires on a deliberately broken fixture | `crates/if-content/tests/*` | `cargo test` |
| Property | An invariant holds for generated inputs (`proptest`) | `crates/if-core/tests/properties.rs` | `cargo test` |
| Facade | A client needs only the `sdk` crate | `tests/facade.rs` | `cargo test` |
| Docs index | Every doc is listed in its folder's `index.toml` | `tests/docs_index.rs` | `cargo test --test docs_index`, the `docs-index` hook |
| Statistical parity | A simulator's distribution matches the reference within a stated tolerance | none yet (Phase 4) | `cargo test` |
| Scenario | A scripted run of commands against the engine ends in the expected state | none yet (Phase 5) | `cargo test` |
| Golden save | An imported or serialized save round-trips byte for byte | none yet (Phase 7) | `cargo test` |

A port follows the order in [proposal workflow](proposal-workflow.md): proposal first, then the tests, then the code.

## Exact parity

- The expected numbers come from the Kotlin tests being ported, or from a table frozen from the Android reference
  commit `acb5e303` in `fixtures/android/` (documented in its `README.md`). The SDK never loads fixtures at runtime;
  only tests read them.
- Compare numbers exactly, never with a tolerance. Where Android works in `Float`, the Rust code works in `f32`
  as well, and the test says so.
- A test that needs a fixture which has not been generated yet is `#[ignore]` with the command that generates it
  (see the tower scaling dump in `fixtures/android/README.md`), and the proposal records the hand-off.
- Name the test after what it checks (`tower_hp_scaling_matches_the_android_dump`), and name the Kotlin test it ports
  in a comment.

## Statistical parity

Stochastic code is checked against a distribution, not a single run: a fixed seed, a large number of draws and a
tolerance written next to the assertion with the reason for it (for example the 100,000-draw case of
`SigilScaledQtyTest`, extra rate in 0.14..0.16). A random outcome is never asserted without a seed.

## Property tests

`proptest` generates inputs for invariants such as `level_for_xp(xp_for_level(n)) == n`, XP being monotonic and
nothing overflowing at the maximum. A property test states its invariant in the function name and keeps the
strategies small enough to run in a few seconds.

## Content tests

Every validation rule has a unit test with a deliberately broken fixture that asserts the exact error (pack, file,
path and field). `android_base_validates` and `the_embedded_example_pack_loads_and_validates` (`if-content`
`tests/load.rs`) require both shipped packs to validate clean, with neither errors nor warnings. Tests that need
the Android data load `content/android_base` with the opt-in `fs` feature (`common::android_base()`); small
fixtures are built in memory (`common::Mem`).

## Determinism check

The SDK crates must not read the wall clock, touch files, the network or the environment, or spawn processes:
time arrives through the `Clock` port, randomness through the `Rng` port and files through an injected
`ContentSource`. The root `clippy.toml` lists the forbidden methods and types under `disallowed-methods` and
`disallowed-types`, each with the reason, and `cargo clippy ... -D warnings` enforces it.

CI also greps the crate sources for clock and global RNG calls, as a second net that no `#[allow]` silences.

Code that legitimately needs one of them opts out on the narrowest item:

```rust
#[allow(clippy::disallowed_methods, reason = "the opt-in `fs` feature is the one place the SDK reads a directory")]
```

Build scripts, the `fs` content source and tests that read fixtures do this today. A new opt-out in library code needs
a reviewer's agreement; the answer is almost always a port.

## Docs index test

`tests/docs_index.rs` walks `docs/` and fails when a `.md` file is missing from the `[[documents]]` of its folder's
`index.toml`, when a listed document, folder or folder index does not exist, or when a sub-folder is not listed under
`[[folders]]`. The message names the `index.toml` and the entry. To fix it, add the entry (title, summary, status,
following its neighbours) or remove the stale one. The same test runs as the `docs-index` hook of `prek.toml` when a
file under `docs/` changes.

## Lints and the minimum Rust version

The workspace lint table in `Cargo.toml` forbids `unsafe_code` and enables `clippy::pedantic` as warnings; CI turns
warnings into errors. Casts that mirror Kotlin truncation stay, with `#[expect(clippy::cast_..., reason = "...")]`
on the narrowest item; an unfulfilled `expect` is itself an error, so a stale one cannot linger.

`rust-version` in the workspace `Cargo.toml` is the oldest toolchain the SDK builds on. The `msrv` CI job runs
`cargo check --workspace --all-targets` on exactly that version; change both together.

## Continuous integration

`.github/workflows/ci.yml` runs on every push to `main` and every pull request against it:

| Job | Step | Command |
| --- | --- | --- |
| `check` | No clock or global RNG in the crate sources | `grep` (see Determinism check) |
| `check` | Formatting | `cargo fmt --all --check` |
| `check` | Lints, warnings denied | `cargo clippy --workspace --all-targets -- -D warnings` |
| `check` | Tests, including the docs index test | `cargo test --workspace` |
| `check` | Build without default features | `cargo build -p if-content --no-default-features` |
| `check` | The workspace without the `luck` feature | `cargo build --no-default-features` |
| `msrv` | Minimum Rust version | `cargo check --workspace --all-targets` on the `rust-version` toolchain |

Run the same commands locally before opening a pull request.
