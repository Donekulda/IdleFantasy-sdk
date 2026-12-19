# Code review with CodeRabbit

> Status: draft.

[CodeRabbit](https://coderabbit.ai) reviews every pull request automatically. It is a helper for fast
development, not a gate: all its checks are warnings, and CI (`.github/workflows/ci.yml`) stays the only thing
that blocks a merge.

## Configuration

`.coderabbit.yaml` in the repository root. Choices and why:

| Setting | Value | Reason |
|---|---|---|
| `reviews.profile` | `chill` | Fewer, higher-signal comments; keeps review cheap while moving fast. |
| `auto_review.base_branches` | `.*` | The SDK is developed on many topic branches; PRs stacked on them are reviewed too. Drafts are skipped. |
| `pre_merge_checks` | `warning` | Title, description and linked-issue checks never block. |
| `path_instructions` | SDK rules | Encodes `AGENTS.md`: docs indexed, proposals never deleted, no wall clock/RNG/IO in crates. |
| `inheritance` | `true` | Merges with the shared base (organization settings and the desktop repository's conventions). |

## Using it as a progress tracker

- The **walkthrough** comment on each PR summarises what changed, by file; read it to see what a branch covers.
- Unresolved review threads and the pre-merge warnings are the list of things left to do before merging.
- Ask `@coderabbitai configuration` in a PR to see the effective configuration after inheritance.
- Commands such as `@coderabbitai review` and `@coderabbitai resolve` work in PR comments.

## Setup

The GitHub App must be installed on the repository (free for public repositories). Nothing in the repository
installs it.

## Simplification pull requests

`simplify/` branches follow [`simplification.md`](simplification.md). Their descriptions carry a
"Needs reviewer decision" list; review those items first.
