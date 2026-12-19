//! Packs loaded over the `android_base` base: table folders, merging, removal, ordering, defines, namespaces,
//! `replace_paths`, provenance, ignore patterns and strictness (ADR 0011).

mod common;

use common::{Mem, android_base, base_define, base_table, with_mod, with_mods};
use if_content::{Content, ContentError, Table};
use serde_json::{Value, json};

fn base() -> Content {
    android_base()
}

fn copper(xp: u32) -> Value {
    let mut ore = base_table("ores")["copper_ore"].clone();
    ore["xp_per_ore"] = json!(xp);
    ore
}

#[test]
fn base_pack_is_described_by_its_index() {
    let c = base();
    assert_eq!(c.packs().len(), 1);
    assert_eq!(c.packs()[0].id, "android_base");
    assert_eq!(c.base_namespace(), "android_base");
    let o = c.origin(Table::Ores, "copper_ore").unwrap();
    assert_eq!(
        (o.pack, o.path.as_ref()),
        (0, "data/android_base/ores/ores.json")
    );
    let o = c.origin(Table::Dungeons, "spider_den").unwrap();
    assert_eq!(o.path, "data/android_base/dungeons/spider_den.json");
    let o = c.origin(Table::Tower, "").unwrap();
    assert_eq!(o.path, "data/android_base/defines/tower.json");
}

#[test]
fn later_pack_replaces_whole_entries() {
    let m = Mem::new().table("ores", json!({ "copper_ore": copper(12345) }));
    let c = with_mod(&m).unwrap();
    let b = base();
    assert_eq!(c.ores["copper_ore"].xp_per_ore, 12345);
    assert_eq!(c.ores.len(), b.ores.len());
    assert_eq!(c.trees, b.trees, "a partial pack leaves other tables alone");
    assert_eq!(c.packs()[1].id, "my_mod");
    let o = c.origin(Table::Ores, "copper_ore").unwrap();
    assert_eq!(
        (o.pack, o.path.as_ref()),
        (1, "data/android_base/ores/my_mod.json")
    );
    assert_eq!(c.origin(Table::Ores, "iron_ore").unwrap().pack, 0);
}

#[test]
fn files_of_one_table_merge_and_an_id_twice_in_one_pack_is_an_error() {
    let mut other = copper(1);
    other["xp_per_ore"] = json!(2);
    let m = Mem::new()
        .with("data/my_mod/ores/a.json", json!({ "one": copper(1) }))
        .with("data/my_mod/ores/b.json", json!({ "two": other }));
    let c = with_mod(&m).unwrap();
    assert!(c.ores.contains_key("my_mod:one") && c.ores.contains_key("my_mod:two"));
    assert_eq!(
        c.origin(Table::Ores, "my_mod:two").unwrap().path,
        "data/my_mod/ores/b.json"
    );

    let m = Mem::new()
        .with("data/my_mod/ores/a.json", json!({ "one": copper(1) }))
        .with("data/my_mod/ores/b.json", json!({ "one": copper(2) }));
    let err = with_mod(&m).unwrap_err();
    assert!(
        matches!(&err, ContentError::DuplicateKey { layer, path, key }
            if layer == "my_mod" && path == "data/my_mod/ores/b.json" && key == "my_mod:one"),
        "{err}"
    );
}

#[test]
fn null_removes_an_entry() {
    let m = Mem::new().table("gems", json!({ "sapphire": null })).with(
        "data/my_mod/dungeons/x.json",
        json!({ "android_base:spider_den": null }),
    );
    let c = with_mod(&m).unwrap();
    let b = base();
    assert!(b.gems.contains_key("sapphire"));
    assert!(!c.gems.contains_key("sapphire"));
    assert_eq!(c.gems.len(), b.gems.len() - 1);
    assert!(c.origin(Table::Gems, "sapphire").is_none());
    assert!(!c.dungeons.contains_key("spider_den"));
    assert!(c.origin(Table::Dungeons, "spider_den").is_none());
}

#[test]
fn an_entry_must_name_its_own_key() {
    let d = base_table("dungeons")["spider_den"].clone();
    let m = Mem::new().table("dungeons", json!({ "spider_lair": d }));
    let err = with_mod(&m).unwrap_err();
    assert!(
        matches!(&err, ContentError::KeyMismatch { key, inner, .. }
            if key == "spider_lair" && inner == "spider_den"),
        "{err}"
    );
}

#[test]
fn new_entries_are_added() {
    let mut d = base_table("dungeons")["spider_den"].clone();
    d["name"] = json!("spider_den_2");
    let m = Mem::new().table("dungeons", json!({ "spider_den_2": d }));
    let c = with_mod(&m).unwrap();
    assert_eq!(c.dungeons.len(), base().dungeons.len() + 1);
    assert!(c.validate().is_clean());
}

#[test]
fn ordered_tables_sort_by_order_then_id() {
    let mercs = base_table("mercenaries");
    let (first_id, first) = mercs
        .as_object()
        .unwrap()
        .iter()
        .find(|(_, m)| m["order"] == 0)
        .unwrap();
    let mut changed = first.clone();
    changed["hire_cost"] = json!(1);
    changed.as_object_mut().unwrap().remove("order");
    let mut late = first.clone();
    late["id"] = json!("zz_merc");
    late["order"] = json!(0);
    let mut early = first.clone();
    early["id"] = json!("aa_merc");
    early["order"] = json!(0);
    let mut last = first.clone();
    last["id"] = json!("new_merc");
    last.as_object_mut().unwrap().remove("order");
    let m = Mem::new().table(
        "mercenaries",
        json!({ first_id: changed, "zz_merc": late, "aa_merc": early, "new_merc": last }),
    );
    let c = with_mod(&m).unwrap();
    let ids: Vec<&str> = c.mercenaries.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(c.mercenaries.len(), base().mercenaries.len() + 3);
    assert_eq!(
        &ids[..3],
        ["aa_merc", first_id.as_str(), "zz_merc"],
        "ties by id"
    );
    assert_eq!(c.mercenaries[1].hire_cost, 1, "kept its order without one");
    assert_eq!(
        *ids.last().unwrap(),
        "new_merc",
        "new without order goes last"
    );
    assert_eq!(c.origin(Table::Mercenaries, first_id).unwrap().pack, 1);
}

#[test]
fn defines_merge_by_section_and_file_order_decides_within_a_pack() {
    let mut arena = base_define("pet_arena");
    arena["trainers"] = json!([]);
    let tower = base_define("tower");
    let mut late_tower = tower.clone();
    late_tower["scaling"]["start_floor"] = json!(7);
    let m = Mem::new()
        .with(
            "data/my_mod/defines/a.json",
            json!({ "pet_arena": arena, "tower": tower }),
        )
        .with("data/my_mod/defines/b.json", json!({ "tower": late_tower }));
    let c = with_mod(&m).unwrap();
    assert!(c.pet_arena.trainers.is_empty());
    assert_eq!(c.origin(Table::PetArena, "").unwrap().pack, 1);
    assert_eq!(c.tower.scaling.start_floor, 7);
    assert_eq!(
        c.origin(Table::Tower, "").unwrap().path,
        "data/my_mod/defines/b.json"
    );
    assert_eq!(c.house_tiles, base().house_tiles, "untouched sections stay");

    let m = Mem::new().with("data/my_mod/defines/a.json", json!({ "towers": {} }));
    assert!(matches!(
        with_mod(&m).unwrap_err(),
        ContentError::Parse { .. }
    ));
}

#[test]
fn ids_are_namespaced_by_their_folder() {
    let m = Mem::new()
        .with(
            "data/my_mod/ores/ores.json",
            json!({ "copper_ore": copper(5) }),
        )
        .with(
            "data/my_mod/ores/more.json",
            json!({ "android_base:iron_ore": base_table("ores")["iron_ore"].clone() }),
        );
    let c = with_mod(&m).unwrap();
    assert_eq!(
        c.ores["my_mod:copper_ore"].xp_per_ore, 5,
        "a bare key is the folder's"
    );
    assert_eq!(
        c.ores["copper_ore"].xp_per_ore,
        base().ores["copper_ore"].xp_per_ore,
        "the base entry of the same key stays"
    );
    assert_eq!(
        c.origin(Table::Ores, "iron_ore").unwrap().pack,
        1,
        "a full id overrides"
    );
    assert!(c.contains(Table::Ores, "android_base:iron_ore"));
    assert!(c.has_item("my_mod:copper_ore"));
    assert_eq!(c.canonical("android_base:iron_ore"), "iron_ore");
}

#[test]
fn a_cross_namespace_reference_must_be_qualified() {
    // An entry of `my_mod` written in the base folder: its bare references are the base's.
    let mut rat = base_table("enemies")["spider"].clone();
    rat["name"] = json!("Rat king");
    let rat = json!({ "my_mod:rat_king": rat });
    let task = base_table("slayer_tasks")["spider"].clone();

    // A bare key in `my_mod`'s own folder is a `my_mod` id.
    let m = Mem::new()
        .with("data/android_base/enemies/rats.json", rat.clone())
        .with(
            "data/my_mod/slayer_tasks/rats.json",
            json!({ "rat_king": task.clone() }),
        );
    let c = with_mod(&m).unwrap();
    assert!(c.slayer_tasks.contains_key("my_mod:rat_king"));
    let report = c.validate();
    assert!(
        report.errors.is_empty(),
        "same namespace resolves bare: {report}"
    );

    // The same bare key in another namespace names another id.
    let m = Mem::new()
        .with("data/android_base/enemies/rats.json", rat.clone())
        .with(
            "data/other/slayer_tasks/rats.json",
            json!({ "rat_king": task.clone() }),
        );
    let report = with_mod(&m).unwrap().validate();
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.key.starts_with("other:rat_king")),
        "a bare key in `other` does not find `my_mod`'s entry: {report}"
    );

    // Qualified, it resolves from anywhere.
    let mut d = base_table("dungeons")["spider_den"].clone();
    d["name"] = json!("my_mod:lair");
    d["enemy_spawns"] = json!([{ "enemy": "my_mod:rat_king", "weight": 1 }]);
    let m = Mem::new()
        .with("data/android_base/enemies/rats.json", rat)
        .with(
            "data/android_base/dungeons/lair.json",
            json!({ "my_mod:lair": d }),
        );
    let report = with_mod(&m).unwrap().validate();
    assert!(report.errors.is_empty(), "qualified resolves: {report}");
}

#[test]
fn bare_sdk_lookups_resolve_in_the_base_namespace() {
    let b = base();
    let v = b.variable("blessing_limit");
    assert!(v.is_some());
    assert_eq!(b.variable("android_base:blessing_limit"), v);
    let ex = Content::embedded().unwrap();
    assert_eq!(ex.base_namespace(), "example");
    assert_eq!(
        ex.variable("blessing_limit"),
        ex.variable("example:blessing_limit")
    );
    assert!(ex.variable("blessing_limit").is_some());
}

#[test]
fn replace_paths_drops_the_earlier_entries_of_a_table() {
    let m = Mem::new()
        .index(
            r#"id = "my_mod"
name = "My mod"
version = "1.0.0"
kind = "mod"
format = { min = 1, max = 1 }
replace_paths = ["ores"]
"#,
        )
        .with(
            "data/my_mod/ores/ores.json",
            json!({ "copper_ore": copper(3) }),
        );
    let c = with_mod(&m).unwrap();
    assert_eq!(c.ores.len(), 1);
    assert!(c.ores.contains_key("my_mod:copper_ore"));
    assert!(c.origin(Table::Ores, "iron_ore").is_none());
    assert_eq!(c.trees, base().trees);
}

#[test]
fn unknown_data_files_name_file_and_pack() {
    let m = Mem::new().with("data/my_mod/ore/ores.json", json!({}));
    let err = with_mod(&m).unwrap_err();
    assert!(
        matches!(&err, ContentError::UnknownFile { layer, path }
            if layer == "my_mod" && path == "data/my_mod/ore/ores.json"),
        "{err}"
    );
    let m = Mem::new().with("data/my_mod/ores.json", json!({}));
    assert!(matches!(
        with_mod(&m).unwrap_err(),
        ContentError::UnknownFile { .. }
    ));
    // Only `.json` files under `data/` are rule content; other files are left to the client.
    let m = Mem::new()
        .raw("README.md", "# my mod")
        .raw("ores.json", "{}")
        .raw("data/my_mod/ores/notes.txt", "x");
    with_mod(&m).unwrap();
}

#[test]
fn hidden_and_underscore_files_are_ignored_by_default() {
    let m = Mem::new()
        .raw("data/my_mod/ores/_draft.json", "not json")
        .raw("data/.hidden/x.json", "not json")
        .raw("_dev/convert/x.json", "not json")
        .raw("data/my_mod/_wip/ores.json", "not json");
    assert_eq!(with_mod(&m).unwrap(), with_mod(&Mem::new()).unwrap());
}

#[test]
fn the_index_describes_the_pack_and_adds_ignore_patterns() {
    let m = Mem::new()
        .index(
            r#"id = "my_mod"
name = "Spiders"
version = "1.2.0"
kind = "mod"
format = { min = 1, max = 2 }
tags = ["combat"]
ignore = ["data/my_mod/drafts/", "*.bak.json"]
unknown_key = 1
"#,
        )
        .raw("data/my_mod/drafts/ores.json", "not json")
        .raw("data/my_mod/dungeons/a.bak.json", "not json")
        .with(
            "data/android_base/dungeons/x.json",
            json!({ "spider_den": null }),
        );
    let c = with_mod(&m).unwrap();
    let info = &c.packs()[1];
    assert_eq!(info.name, "Spiders");
    assert_eq!(info.version, "1.2.0");
    assert_eq!(info.tags, ["combat"]);
    assert!(!c.dungeons.contains_key("spider_den"));
}

#[test]
fn a_missing_or_invalid_index_is_an_error() {
    let mut m = Mem::new();
    m = m.raw(if_content::INDEX, "id = 3");
    let err = with_mod(&m).unwrap_err();
    assert!(
        matches!(&err, ContentError::Index { layer, .. } if layer == "pack"),
        "{err}"
    );

    let m = Mem::new().index(
        r#"id = "my_mod"
name = "x"
version = "1"
kind = "mod"
format = { min = 2, max = 3 }
"#,
    );
    let err = with_mod(&m).unwrap_err();
    assert!(
        matches!(&err, ContentError::Format { layer, min: 2, max: 3, supported: 1 } if layer == "my_mod"),
        "{err}"
    );
}

#[test]
fn parse_errors_name_the_pack() {
    let m = Mem::new().raw("data/my_mod/ores/ores.json", "{");
    let err = with_mod(&m).unwrap_err();
    assert!(
        matches!(&err, ContentError::Parse { layer, path, .. }
            if layer == "my_mod" && path == "data/my_mod/ores/ores.json"),
        "{err}"
    );
    assert!(err.to_string().starts_with("[my_mod]"), "{err}");
}

#[test]
fn validation_reports_the_pack_of_a_broken_entry() {
    let mut d = base_table("dungeons")["spider_den"].clone();
    d["enemy_spawns"][0]["enemy"] = json!("no_such_enemy");
    let m = Mem::new().with(
        "data/android_base/dungeons/spiders.json",
        json!({ "spider_den": d }),
    );
    let report = with_mod(&m).unwrap().validate();
    assert_eq!(report.errors.len(), 1, "{report}");
    let issue = &report.errors[0];
    assert_eq!(issue.layer, "my_mod");
    assert_eq!(issue.file, "data/android_base/dungeons/spiders.json");
    assert_eq!(issue.key, "spider_den.enemy_spawns[0].enemy");
    assert!(
        issue
            .to_string()
            .starts_with("[my_mod] data/android_base/dungeons/spiders.json @"),
        "{issue}"
    );
}

#[test]
fn later_mod_wins() {
    let (a, b) = (
        Mem::new().table("ores", json!({ "copper_ore": copper(1) })),
        Mem::new().table("ores", json!({ "copper_ore": copper(2) })),
    );
    let c = with_mods(&[&a, &b]).unwrap();
    assert_eq!(c.ores["copper_ore"].xp_per_ore, 2);
    assert_eq!(c.origin(Table::Ores, "copper_ore").unwrap().pack, 2);
    assert_eq!(c.packs().len(), 3);
}

#[test]
fn a_mod_cannot_be_the_base() {
    let m = Mem::new();
    let err = Content::from_source(&m).unwrap_err();
    assert!(
        matches!(&err, ContentError::WrongKind { id, expected: "base" } if id == "my_mod"),
        "{err}"
    );
}

#[test]
fn a_base_cannot_be_a_mod() {
    let other_base = Mem::new().index(
        "id = \"my_mod\"\nname = \"x\"\nversion = \"1\"\nkind = \"base\"\nformat = { min = 1, max = 1 }\n",
    );
    let err = with_mod(&other_base).unwrap_err();
    assert!(
        matches!(&err, ContentError::WrongKind { id, expected: "mod" } if id == "my_mod"),
        "{err}"
    );
}

#[test]
fn only_the_data_folder_holds_rule_content() {
    // `database/` merely starts with the letters `data`.
    let m = Mem::new().raw("database/ores.json", "{}");
    with_mod(&m).unwrap();
}

#[test]
fn one_curve_written_twice_in_a_define_file_is_an_error() {
    let curve = base_define("curves")["chaos_intervention"].clone();
    let m = Mem::new().define(
        "curves",
        json!({ "my_curve": curve.clone(), "android_base:my_curve": curve }),
    );
    let err = with_mod(&m).unwrap_err();
    assert!(
        matches!(&err, ContentError::DuplicateKey { key, .. } if key == "my_curve"),
        "{err}"
    );
}

#[test]
fn an_entry_in_a_mod_namespace_may_name_itself_bare_or_qualified() {
    let npc = base_table("thieving_npcs")["peasant"].clone();
    let (mut bare, mut full) = (npc.clone(), npc);
    bare["key"] = json!("bandit");
    full["key"] = json!("my_mod:thug");
    let m = Mem::new().with(
        "data/my_mod/thieving_npcs/gang.json",
        json!({ "bandit": bare, "thug": full }),
    );
    let c = with_mod(&m).unwrap();
    assert!(c.thieving_npcs.contains_key("my_mod:bandit"));
    assert!(c.thieving_npcs.contains_key("my_mod:thug"));
}

#[test]
fn entry_requirements_resolve_in_the_file_namespace() {
    // `skill: combat` stays bare: `combat` is a reserved ID, the same in every pack.
    let quest = base_table("quests")["combat_kills_1"].clone();
    let mut first = quest.clone();
    first["id"] = json!("first");
    let mut second = quest;
    second["id"] = json!("second");
    second["requires"] = json!([
        { "entry": { "table": "quests", "key": "first" } },
        { "entry": { "table": "quests", "key": "android_base:combat_kills_1" } }
    ]);
    let m = Mem::new().with(
        "data/my_mod/quests/chain.json",
        json!({ "first": first, "second": second }),
    );
    let c = with_mod(&m).unwrap();
    let requires = format!("{:?}", c.quests["my_mod:second"].requires);
    assert!(requires.contains("\"my_mod:first\""), "{requires}");
    assert!(requires.contains("\"combat_kills_1\""), "{requires}");
    let report = c.validate();
    assert!(report.errors.is_empty(), "{report}");
}

#[test]
fn infinite_runes_resolve_like_item_ids() {
    let mut air = base_table("equipment")["staff_of_air"].clone();
    air["infinite_runes"] = json!("android_base:air_rune");
    let mut all = air.clone();
    all["infinite_runes"] = json!("all");
    let m = Mem::new().with(
        "data/my_mod/equipment/staves.json",
        json!({ "air_staff": air, "all_staff": all }),
    );
    let c = with_mod(&m).unwrap();
    assert_eq!(
        c.equipment["my_mod:air_staff"].infinite_runes.as_deref(),
        Some("air_rune")
    );
    assert_eq!(
        c.equipment["my_mod:all_staff"].infinite_runes.as_deref(),
        Some("all")
    );
    let report = c.validate();
    assert!(
        !report.errors.iter().any(|e| e.message.contains("rune")),
        "{report}"
    );
}

#[test]
fn a_reserved_key_means_the_shared_entry_in_every_pack() {
    let mut mining = base_table("skills")["mining"].clone();
    mining["max_level"] = json!(120);
    let m = Mem::new()
        .with("data/my_mod/skills/mining.json", json!({ "mining": mining }))
        .with(
            "data/my_mod/defines/limits.json",
            json!({ "variables": { "int": { "blessing_limit": { "value": 3, "doc": "More blessings." } } } }),
        );
    let c = with_mod(&m).unwrap();
    assert!(!c.skills.contains_key("my_mod:mining"));
    // The shared entry is replaced; its other bare references are still the mod's own (`my_mod:copper_ore`).
    assert_eq!(c.skills["mining"].max_level, 120);
    assert_eq!(c.variable("blessing_limit"), Some(3.0));
    assert!(if_content::is_reserved("mining") && !if_content::is_reserved("iron_ore"));
}

#[test]
fn a_mod_entry_under_a_reserved_name_is_its_own_with_a_warning() {
    let mining = base_table("skills")["mining"].clone();
    let mut own = mining;
    own["name"] = json!("my_mod:mining");
    let m = Mem::new().with(
        "data/my_mod/skills/mining.json",
        json!({ "my_mod:mining": own }),
    );
    let c = with_mod(&m).unwrap();
    assert!(c.skills.contains_key("my_mod:mining"));
    let report = c.validate();
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.key == "my_mod:mining" && w.message.contains("reserved ID `mining`")),
        "{report}"
    );
}
