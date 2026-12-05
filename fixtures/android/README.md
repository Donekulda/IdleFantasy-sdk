# Android fixtures

Data frozen from the Android reference at commit `acb5e303` (IdleFantasy-android), used only by parity tests.
The SDK never loads these files at runtime.

- `xp_table.json`: total XP per level. Android never loaded it (`XpTable.kt` computes the curve from a formula);
  the SDK keeps it to check its own XP formula against.
