# The `example` content pack

The SDK embeds this pack (`Content::embedded()`). It is the documented sample of the pack format and the
fallback base a host gets when it has no other base pack. It is a small, reference-closed sample of the
`android_base` pack: every table has a few entries, and every reference resolves, so the pack validates clean.

The format is defined in ADR 0011 and `docs/design/content-and-text.md`. In short:

- `content.index.toml` declares the pack: `id` (equal to the folder name), `name`, `version`, `kind` (`base` or
  `mod`), `format = { min, max }`, and optionally `sdk`, `tags`, `picture`, `description`, `[[depends]]`,
  `replace_paths` and `ignore`.
- Each table is the folder `data/<namespace>/<table>/`. Every `.json` file in it is an object `id -> entry`; the
  files merge in file-name order and the file names are free. `equipment/` is split by slot and
  `smithing_recipes/` by type to show a table spread over several files.
- Ordered tables (`mercenaries`, `blessings`, `daily_quests`, `weekly_quests`, `guild_daily_quests`) sort by the
  entry's `order` field, then by id.
- `data/<namespace>/defines/` holds the single objects (`pet_arena`, `house_tiles`, `tower`) and the `variables`
  and `curves` sections; each file may carry any of them.
- An id written bare belongs to the namespace of the folder it is in. A mod overrides an entry of this pack by
  writing it under `data/example/<table>/` or by its full id `example:<key>`; `null` removes it.
- Paths starting with `.` or `_` are ignored (`_dev/`, `.build/`).
