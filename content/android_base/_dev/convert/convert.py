#!/usr/bin/env python3
"""One-off converter: the old single-layer `sdk/content/` layout -> the `android_base` pack (ADR 0011).

Kept for traceability; the loader ignores `_dev/`. Run from the SDK root:

    python3 content/android_base/_dev/convert/convert.py <old-content-dir> <pack-dir>

Every table becomes the folder `data/android_base/<table>/` of `id -> entry` objects. Large tables are split by
their natural field; small ones stay one file named after the table. Former list files get an `order` field from
their position, former single-object files and `variables.json` / `curves.json` move to `defines/`.
"""

import json
import sys
from collections import defaultdict
from pathlib import Path

NS = "android_base"

# old file -> (table, how the entries are stored, the inner key field for lists/families)
OBJECTS = {
    "items.json": "item_categories",
    "ores.json": "ores",
    "trees.json": "trees",
    "gems.json": "gems",
    "fish.json": "fish",
    "logs.json": "logs",
    "agility_courses.json": "agility_courses",
    "bones.json": "bones",
    "runes.json": "runes",
    "spells.json": "spells",
    "crops.json": "crops",
    "enemies.json": "enemies",
    "raid_bosses.json": "bosses",
    "equipment.json": "equipment",
    "equipment_sets.json": "equipment_sets",
    "slayer_tasks.json": "slayer_tasks",
    "recipes/smithing.json": "smithing_recipes",
    "recipes/cooking.json": "cooking_recipes",
    "recipes/fletching.json": "fletching_recipes",
    "recipes/crafting.json": "crafting_recipes",
    "recipes/herblore.json": "herblore_recipes",
    "recipes/construction.json": "construction_recipes",
    "quests.json": "quests",
    "guild_quests.json": "guild_quests",
    "seasonal_events.json": "seasonal_events",
    "pets.json": "pets",
    "marketplace.json": "marketplace",
    "carnival_prizes.json": "carnival_prizes",
    "buildings.json": "town_buildings",
    "spheres.json": "spheres",
    "effects.json": "effects",
}
# Arrays whose entries carry their key; the file order is kept as `order`.
ORDERED = {
    "mercenaries.json": ("mercenaries", "id"),
    "blessings.json": ("blessings", "key"),
    "daily_quests.json": ("daily_quests", "id"),
    "weekly_quests.json": ("weekly_quests", "id"),
    "guild_daily_quests.json": ("guild_daily_quests", "id"),
}
# Arrays whose entries carry their key; order is irrelevant (the SDK keys them).
KEYED = {
    "thieving_npcs.json": ("thieving_npcs", "key"),
    "prestige_paths.json": ("prestige_trees", "skill"),
}
# Folders with one entry per file, keyed by an inner field; each keeps its own file.
FAMILIES = {
    "skills": "name",
    "dungeons": "name",
    "skilling_dungeons": "name",
    "trade_routes": "id",
}
DEFINES = {
    "pet_arena.json": "pet_arena",
    "house_tiles.json": "house_tiles",
    "tower.json": "tower",
    "variables.json": "variables",
    "curves.json": "curves",
}
# Tables split by a field of the entry (R5).
SPLIT_BY = {
    "equipment": "slot",
    "quests": "skill",
    "guild_quests": "guild",
    "guild_daily_quests": "guild",
    "smithing_recipes": "type",
    "crafting_recipes": "type",
    "fletching_recipes": "type",
    "pets": "rarity",
}


def load(path: Path):
    with path.open(encoding="utf-8") as f:
        return json.load(f)


def write(path: Path, value) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8") as f:
        json.dump(value, f, indent=2, ensure_ascii=False)
        f.write("\n")


def table_dir(out: Path, table: str) -> Path:
    return out / "data" / NS / table


def emit(out: Path, table: str, entries: dict, group=None) -> None:
    """Writes `entries` into the table folder, split by `group(entry)` when given."""
    if group is None:
        write(table_dir(out, table) / f"{table}.json", entries)
        return
    groups = defaultdict(dict)
    for key, entry in entries.items():
        groups[group(key, entry)][key] = entry
    for name, part in sorted(groups.items()):
        write(table_dir(out, table) / f"{name}.json", part)


def enemy_groups(old: Path):
    """Each enemy goes to the file of the first dungeon (by name) that spawns it."""
    home = {}
    for f in sorted((old / "dungeons").glob("*.json")):
        d = load(f)
        for spawn in d.get("enemy_spawns", []):
            home.setdefault(spawn["enemy"], d["name"])
    return lambda key, _entry: home.get(key, "unassigned")


def by_field(field: str):
    return lambda _key, entry: str(entry.get(field) or "other")


def convert(old: Path, out: Path) -> None:
    seen = {"layer.json"}
    for name, table in OBJECTS.items():
        seen.add(name)
        entries = load(old / name)
        if table == "enemies":
            emit(out, table, entries, enemy_groups(old))
        elif table in SPLIT_BY:
            emit(out, table, entries, by_field(SPLIT_BY[table]))
        else:
            emit(out, table, entries)
    for name, (table, key) in ORDERED.items():
        seen.add(name)
        entries = {}
        for i, entry in enumerate(load(old / name)):
            entries[entry[key]] = {"order": i, **entry}
        group = by_field(SPLIT_BY[table]) if table in SPLIT_BY else None
        emit(out, table, entries, group)
    for name, (table, key) in KEYED.items():
        seen.add(name)
        emit(out, table, {e[key]: e for e in load(old / name)})
    for folder, key in FAMILIES.items():
        for f in sorted((old / folder).glob("*.json")):
            seen.add(f"{folder}/{f.name}")
            entry = load(f)
            write(table_dir(out, folder) / f.name, {entry[key]: entry})
    for name, section in DEFINES.items():
        seen.add(name)
        write(out / "data" / NS / "defines" / name, {section: load(old / name)})
    leftover = sorted(
        str(p.relative_to(old))
        for p in old.rglob("*.json")
        if str(p.relative_to(old)) not in seen and out not in p.parents
    )
    if leftover:
        sys.exit(f"unconverted files: {leftover}")


if __name__ == "__main__":
    convert(Path(sys.argv[1]), Path(sys.argv[2]))
