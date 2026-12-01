# Documentation concept

Development documentation for the Idle Fantasy SDK: the Rust library that owns the game rules and state of an
Idle Fantasy game and is consumed by thin clients (a Bevy desktop client, the Android app, others). It is written
for both humans and AI agents, so it is machine-navigable: every folder has an `index.toml` describing what it
contains.

## Principles

1. **The SDK stands on its own.** This repository is used as a submodule by clients, but its documentation does
   not depend on any of them. Client concerns (screens, audio, notifications) are out of scope.
2. **The Android game is a reference, not a specification.** The Android Idle Fantasy app
   ([IdleFantasy-android](https://github.com/Donekulda/IdleFantasy-android)) is a tested, debugged baseline that
   gives the SDK a standard structure to start from. Authors may follow it closely, adapt it or reinterpret it
   freely; see [ADR 0001](architecture/decisions/0001-android-as-reference.md).
3. **Proposals leave a paper trail.** Whenever SDK code is modelled on Android code, a proposal in
   [`proposals/`](proposals/index.toml) records the origin and how it would replace the original. Proposals are
   never deleted, only decided on or superseded, so the history of every borrowed rule stays traceable.
4. **The domain is the unit of rules documentation.** Each game system has a folder in
   [`domains/`](domains/index.toml); `rules.md` there describes what the SDK implements, whatever its origin.
5. **The index is binding.** No document or folder exists outside the `index.toml` of its folder.
6. **Navigate top-down through indexes.** Read `docs/index.toml`, pick a folder, open its `index.toml`, and so
   on down to the document.
7. **A stub beats nothing.** A new document starts with status `planned` and a one-sentence body.

## Structure

```text
docs/
├── CONCEPT.md            # this file
├── index.toml            # root index
├── architecture/         # SDK shape, boundaries towards clients
│   └── decisions/        # ADRs (numbered decision records)
├── design/               # internal design: crates, state model, engine API, content, persistence
├── domains/              # game domains (one folder = one game system): rules and formulas
├── proposals/            # porting proposals from the Android reference (paper trail)
│   └── <domain>/         # created on demand, one folder per domain
└── process/              # proposal workflow, testing, documentation conventions
```

Every domain folder contains the same core documents:

| File | Content |
|---|---|
| `overview.md` | What the domain is, how it fits into the game, dependencies on other domains |
| `rules.md` | Rules, formulas, data tables as implemented by the SDK; links to the proposals they came from |

A domain may add further documents and subfolders when the split is natural.

## `index.toml` format

Every folder (including subfolders) has an `index.toml` with the same schema:

```toml
[folder]
name    = "combat"                 # folder name
title   = "Combat"                 # human-readable title
summary = "One sentence about the contents."
layer   = "rules"                  # rules | design | proposals | meta
parent  = "../index.toml"          # absent only in the root

[[documents]]                      # files in this folder
path    = "overview.md"            # relative to the folder
title   = "Domain overview"
summary = "One sentence."
status  = "planned"                # planned | draft | stable | deprecated

[[folders]]                        # subfolders
path    = "dungeons"
index   = "dungeons/index.toml"    # always links to the subfolder's index
title   = "Dungeons"
```

Documents under `proposals/` carry additional keys, described in
[proposal workflow](process/proposal-workflow.md):

```toml
[[documents]]
path      = "xp-table.md"
title     = "Proposal: XpTable"
summary   = "Origin of the Android XP table and its SDK replacement."
status    = "draft"
decision  = "open"                 # open | accepted | adapted | rejected | implemented | superseded
fidelity  = "faithful"             # faithful | adapted | reinterpreted | not-adopted
origin    = ["app/src/main/kotlin/com/fantasyidler/simulator/XpTable.kt"]
reference = "acb5e303"             # analysed commit of IdleFantasy-android
```

Rules:

- `path` and `index` are relative to the folder the index lives in.
- Every `.md` in a folder is listed under `[[documents]]`; every subfolder is listed under `[[folders]]` and
  has its own `index.toml`.
- `status`: `planned` (stub only), `draft` (in progress), `stable` (matches the implementation), `deprecated`.

## Adding content

- **New document:** create the `.md` and add a `[[documents]]` block to the `index.toml` of the same folder.
- **New domain or subfolder:** create the folder with an `index.toml`, add a `[[folders]]` entry to the parent's
  index and set `parent`.
- **New proposal:** follow [proposal workflow](process/proposal-workflow.md) and the
  [template](proposals/template.md).
- **Move or delete:** update every affected index in the same commit. Proposals are not deleted.
- **Decisions affecting architecture:** add an ADR in `architecture/decisions/` with the next number.

Terms follow the [glossary](domains/glossary.md). All documentation is written in English.
