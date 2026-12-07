# Android fixtures

Data frozen from the Android reference at commit `acb5e303` (IdleFantasy-android), used only by parity tests.
The SDK never loads these files at runtime.

- `xp_table.json`: total XP per level. Android never loaded it (`XpTable.kt` computes the curve from a formula);
  the SDK keeps it to check its own XP formula against.

## Tower scaling dump (to be generated)

`tower_scaling.json` is not checked in yet: it needs the Kotlin code to run. It is the parity evidence for
`if_core::sim::tower::hp_scaling_mult` (see `docs/proposals/combat/tower-scaling.md`). To generate it, add a throwaway JVM test
or `main` to the Android repository at `acb5e303` that writes

```json
{ "hp_mult": { "0": 1.0, "1": 1.0, "...": 0.0, "300": 10.0 } }
```

with one entry per floor `0..=300`, the value being `TowerScaling.hpScalingMult(floor)` (a `Float`) printed with
`Float.toString()`, and save it as `fixtures/android/tower_scaling.json`. Then run
`cargo test -p if-core --test tower -- --ignored tower_hp_scaling_matches_the_android_dump`.
The scaled enemies (`statScalingMult` is private in Kotlin) are a follow-up dump.
