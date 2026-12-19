# Code simplification

> Status: draft.

How the SDK is simplified: reviewing existing code for clarity, reuse and efficiency, and pruning tests and
comments that protect nothing, **without changing behaviour**. The rules were agreed for the first whole-SDK
simplification pass (December 2026) and apply to every later one.

## Branches and pull requests

- Simplification work lives on branches named **`simplify/<topic>`**, one topic per branch and pull request
  (for example `simplify/tests`, `simplify/comments`, `simplify/content-loading`). This is a project extension of
  [Conventional Branch](https://conventionalbranch.org/), which defines `feat/`, `fix/`, `chore/` and others but no
  prefix for behaviour-preserving cleanup.
- Each branch is cut **from `main`**, independently. Branches are not stacked on each other; when two touch the
  same file, the pull request description states the merge order and the later branch is updated after the
  earlier one lands.
- A defect found while simplifying is **not** fixed on a `simplify/` branch: it goes to its own `fix/<topic>`
  branch. New content goes to `content/<topic>`. A simplification pull request changes no observable behaviour.
- Docs-only parts of a pass (stale rules, wrong phase numbers in docs) go to `simplify/design`.

## Code that does nothing

Stubs, placeholders, provisional values, unread fields, hooks nothing varies, impls that return a constant
"until X arrives":

1. **Check the design docs first**: the ADRs, proposals, `docs/domains/*/rules.md` and the task tracker
   (`docs/sdk/todo/` in the desktop repository).
2. If the code belongs to a documented design but no todo tracks the missing part, **add the todo entry**, citing
   the code and the document that backs it. Keep the code.
3. If nothing documents it, it is forgotten code: **delete it**.

## Comments

- The task tracker is the only place that says *when* something is built. Code and code comments carry **no phase
  numbers** and no "until X" or "provisional" notes; such a comment is deleted once a todo entry covers what it
  promised.
- Public `///` docs are the API contract and stay; only their stale clauses are trimmed.
- Comments that [`testing.md`](testing.md) requires (the Kotlin test a parity test ports) stay.

## Tests

- A test is deleted only after it and the test named as its replacement both pass, and the overlap is exact.
- Where the overlap is only arguable, the test stays and is listed in the pull request (see below). A coverage
  comparison before and after (`cargo llvm-cov`) may settle a borderline case.
- `crates/if-core/tests/android_parity.rs` is the single authority for numbers ported from the Android tests; a
  unit test that pins a case parity does not cover is kept.

## Public API

Simplification adds public items but does not remove or change them. An exception needs an explicit decision,
recorded in the pull request, and is acceptable only while the SDK is unpublished.

## When unsure

Ask, or list the item in the pull request description under a **"Needs reviewer decision"** heading with the
evidence. Do not apply a change whose behaviour preservation cannot be shown.

## Verification

Every simplification pull request passes, before review:

- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`;
- expected values in existing tests unchanged (a simplification that needs a test's expectation changed is not a
  simplification);
- a local CodeRabbit review (`coderabbit review --agent --base main`), see [`code-review.md`](code-review.md).
