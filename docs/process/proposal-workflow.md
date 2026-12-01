# Proposal workflow

How porting proposals from the Android reference are written, decided on and kept as a paper trail.

> Status: draft.

## When a proposal is required

Write a proposal **before** designing an SDK function, struct, module or content schema that is modelled on code
or data from the Android app ([IdleFantasy-android](https://github.com/Donekulda/IdleFantasy-android)). One
proposal covers one coherent unit (a simulator, a formula helper, a model, a JSON file family). Original SDK
features with no Android counterpart need no proposal; document them in `domains/*/rules.md` directly.

Proposals contain **only** two things: the *origin* (what Android does and where) and the *proposal* (how the SDK
would replace it). They are not implementation plans and never contain finished code — Rust appears only as
signature and type sketches.

## Where proposals live

- `docs/proposals/<domain>/<kebab-name>.md`, where `<domain>` matches a folder in `docs/domains/`.
- Cross-cutting units with no single domain (save import, RNG, text keys) go to `docs/proposals/core/`.
- Create the domain folder with its `index.toml` on first use and add it to `docs/proposals/index.toml`.
- Start from [`proposals/template.md`](../proposals/template.md).

## Index metadata

Each proposal's `[[documents]]` entry carries, in addition to the standard keys:

| Key | Values | Meaning |
|---|---|---|
| `decision` | `open`, `accepted`, `adapted`, `rejected`, `implemented`, `superseded` | Where the proposal stands |
| `fidelity` | `faithful`, `adapted`, `reinterpreted`, `not-adopted` | How closely the SDK follows Android |
| `origin` | list of paths | Source files relative to the Android repository root |
| `reference` | commit hash | Android commit the origin was analysed at |
| `superseded_by` | path | Only when `decision = "superseded"` |

## Lifecycle

```text
open ──► accepted ──────────┐
   ├──► adapted ────────────┼──► implemented
   ├──► rejected            │
   └──► superseded ◄────────┘ (a newer proposal replaces it)
```

- **open** — written, waiting for a decision.
- **accepted** — will be implemented as proposed.
- **adapted** — will be implemented with author changes; the *Decision log* section says which.
- **rejected** — not taken; the reason stays recorded.
- **implemented** — code exists; the proposal links the SDK module and the `rules.md` section.
- **superseded** — replaced by a newer proposal (e.g. after a re-analysis of a newer Android commit).

Proposals are **never deleted**. When the Android reference changes, write a new proposal (or append a dated
entry to the decision log) instead of rewriting history.

## Fidelity

The SDK uses Android as a tested baseline, not as a limit. Authors choose the fidelity per unit:

- **faithful** — same behaviour, numeric parity expected; only the shape changes (types, ports, no platform code).
- **adapted** — same intent, deliberate changes (bug fixes, simplification, generalisation).
- **reinterpreted** — the idea is kept, the rules are redesigned by the authors.
- **not-adopted** — documented for the record, not taken into the SDK.

Every deviation from Android is listed in the proposal's *Deviations* section, with a reason. This is what keeps
a later integration into the Android app possible: the integrator knows exactly what changes when the original
code is replaced by the SDK.

## Who writes them

Humans or AI agents. The `sdk-port-proposer` subagent of the desktop client repository is set up to produce
proposals in this format; any agent may do the same by following this document and the template.
