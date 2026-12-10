//! Mod layers over the embedded base: merging, removal, provenance, ignore patterns and strictness.

use std::borrow::Cow;
use std::collections::BTreeMap;

use if_content::{
    Content, ContentError, ContentSource, EmbeddedContent, Layer, SourceError, Table,
};
use serde_json::{Value, json};

/// An in-memory layer.
#[derive(Default)]
struct Mem(BTreeMap<String, String>);

impl Mem {
    #[expect(
        clippy::needless_pass_by_value,
        reason = "test helper: callers build the JSON inline"
    )]
    fn with(mut self, path: &str, value: Value) -> Self {
        self.0.insert(path.to_owned(), value.to_string());
        self
    }

    fn raw(mut self, path: &str, text: &str) -> Self {
        self.0.insert(path.to_owned(), text.to_owned());
        self
    }
}

impl ContentSource for Mem {
    fn read(&self, path: &str) -> Result<Cow<'static, str>, SourceError> {
        self.0
            .get(path)
            .map(|t| Cow::Owned(t.clone()))
            .ok_or(SourceError::Missing)
    }

    fn files(&self) -> Result<Vec<String>, SourceError> {
        Ok(self.0.keys().cloned().collect())
    }
}

fn base_json(path: &str) -> Value {
    serde_json::from_str(&EmbeddedContent.read(path).unwrap()).unwrap()
}

fn with_mod(m: &Mem) -> Result<Content, ContentError> {
    Content::embedded_with(&[Layer::new("my_mod", m)])
}

fn base() -> Content {
    Content::embedded().unwrap()
}

#[test]
fn base_layer_has_manifest() {
    let c = base();
    assert_eq!(c.layers().len(), 1);
    assert_eq!(c.layers()[0].name, "base");
    assert_eq!(c.content_version(), Some(1));
    let o = c.origin(Table::Ores, "copper_ore").unwrap();
    assert_eq!((o.layer, o.path.as_ref()), (0, "ores.json"));
    let o = c.origin(Table::Dungeons, "spider_den").unwrap();
    assert_eq!(o.path, "dungeons/spider_den.json");
}

#[test]
fn later_layer_replaces_whole_entries() {
    let mut ore = base_json("ores.json")["copper_ore"].clone();
    ore["xp_per_ore"] = json!(12345);
    let m = Mem::default().with("ores.json", json!({ "copper_ore": ore }));
    let c = with_mod(&m).unwrap();
    let b = base();
    assert_eq!(c.ores["copper_ore"].xp_per_ore, 12345);
    assert_eq!(c.ores.len(), b.ores.len());
    assert_eq!(
        c.trees, b.trees,
        "a partial layer leaves other tables alone"
    );
    assert_eq!(c.layers()[1].name, "my_mod");
    let o = c.origin(Table::Ores, "copper_ore").unwrap();
    assert_eq!((o.layer, o.path.as_ref()), (1, "ores.json"));
    assert_eq!(c.origin(Table::Ores, "iron_ore").unwrap().layer, 0);
}

#[test]
fn null_removes_an_entry() {
    let m = Mem::default()
        .with("gems.json", json!({ "sapphire": null }))
        .with("dungeons/spider_den.json", Value::Null);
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
fn family_entry_is_keyed_by_name_not_file_name() {
    let mut d = base_json("dungeons/spider_den.json");
    d["recommended_level"] = json!(77);
    let m = Mem::default().with("dungeons/my_spiders.json", d);
    let c = with_mod(&m).unwrap();
    assert_eq!(c.dungeons.len(), base().dungeons.len());
    let o = c.origin(Table::Dungeons, "spider_den").unwrap();
    assert_eq!((o.layer, o.path.as_ref()), (1, "dungeons/my_spiders.json"));
}

#[test]
fn new_entries_are_added() {
    let mut d = base_json("dungeons/spider_den.json");
    d["name"] = json!("spider_den_2");
    let m = Mem::default().with("dungeons/spider_den_2.json", d);
    let c = with_mod(&m).unwrap();
    assert_eq!(c.dungeons.len(), base().dungeons.len() + 1);
    assert!(c.validate().is_clean());
}

#[test]
fn same_name_twice_in_one_layer_is_an_error() {
    let d = base_json("dungeons/spider_den.json");
    let m = Mem::default()
        .with("dungeons/a.json", d.clone())
        .with("dungeons/b.json", d);
    let err = with_mod(&m).unwrap_err();
    assert!(
        matches!(&err, ContentError::DuplicateName { layer, dir, key }
            if layer == "my_mod" && dir == "dungeons" && key == "spider_den"),
        "{err}"
    );
}

#[test]
fn id_lists_merge_by_id() {
    let mercs = base_json("mercenaries.json");
    let mut first = mercs[0].clone();
    let id = first["id"].as_str().unwrap().to_owned();
    first["hire_cost"] = json!(1);
    let mut new = mercs[0].clone();
    new["id"] = json!("new_merc");
    let m = Mem::default().with("mercenaries.json", json!([first, new]));
    let c = with_mod(&m).unwrap();
    let b = base();
    assert_eq!(c.mercenaries.len(), b.mercenaries.len() + 1);
    assert_eq!(c.mercenaries[0].id.as_str(), id, "replaced in place");
    assert_eq!(c.mercenaries[0].hire_cost, 1);
    assert_eq!(c.mercenaries.last().unwrap().id, "new_merc");
    assert_eq!(c.origin(Table::Mercenaries, &id).unwrap().layer, 1);
}

#[test]
fn duplicate_id_in_one_layer_is_an_error() {
    let merc = base_json("mercenaries.json")[0].clone();
    let m = Mem::default().with("mercenaries.json", json!([merc.clone(), merc]));
    let err = with_mod(&m).unwrap_err();
    assert!(
        matches!(&err, ContentError::DuplicateKey { layer, path, .. }
            if layer == "my_mod" && path == "mercenaries.json"),
        "{err}"
    );
}

#[test]
fn single_object_tables_are_replaced_whole() {
    let mut arena = base_json("pet_arena.json");
    arena["trainers"] = json!([]);
    let m = Mem::default().with("pet_arena.json", arena);
    let c = with_mod(&m).unwrap();
    assert!(c.pet_arena.trainers.is_empty());
    assert_eq!(c.origin(Table::PetArena, "").unwrap().layer, 1);
}

#[test]
fn unknown_json_file_names_file_and_layer() {
    let m = Mem::default().with("ore.json", json!({}));
    let err = with_mod(&m).unwrap_err();
    assert!(
        matches!(&err, ContentError::UnknownFile { layer, path }
            if layer == "my_mod" && path == "ore.json"),
        "{err}"
    );
    // Only `.json` files are content; other files are left to the client.
    let m = Mem::default().raw("README.md", "# my mod");
    with_mod(&m).unwrap();
}

#[test]
fn hidden_and_underscore_files_are_ignored_by_default() {
    let m = Mem::default()
        .raw("_draft.json", "not json")
        .raw(".hidden/x.json", "not json")
        .raw("dungeons/_wip.json", "not json");
    assert_eq!(with_mod(&m).unwrap(), with_mod(&Mem::default()).unwrap());
}

#[test]
fn manifest_names_the_layer_and_adds_ignore_patterns() {
    let m = Mem::default()
        .with(
            "layer.json",
            json!({ "name": "spiders", "version": "1.2.0", "ignore": ["drafts/", "*.bak.json"], "x": 1 }),
        )
        .raw("drafts/ores.json", "not json")
        .raw("dungeons/spider_den.bak.json", "not json")
        .with("dungeons/spider_den.json", Value::Null);
    let c = with_mod(&m).unwrap();
    let info = &c.layers()[1];
    assert_eq!(info.name, "spiders");
    assert_eq!(info.version.as_deref(), Some("1.2.0"));
    assert_eq!(info.content_version, None);
    assert!(!c.dungeons.contains_key("spider_den"));
}

#[test]
fn invalid_manifest_is_an_error() {
    let m = Mem::default().with("layer.json", json!({ "ignore": "drafts/" }));
    let err = with_mod(&m).unwrap_err();
    assert!(
        matches!(&err, ContentError::Manifest { layer, .. } if layer == "my_mod"),
        "{err}"
    );
}

#[test]
fn parse_errors_name_the_layer() {
    let m = Mem::default().raw("ores.json", "{");
    let err = with_mod(&m).unwrap_err();
    assert!(
        matches!(&err, ContentError::Parse { layer, path, .. } if layer == "my_mod" && path == "ores.json"),
        "{err}"
    );
    assert!(err.to_string().starts_with("[my_mod]"), "{err}");
}

#[test]
fn validation_reports_the_layer_of_a_broken_entry() {
    let mut d = base_json("dungeons/spider_den.json");
    d["enemy_spawns"][0]["enemy"] = json!("no_such_enemy");
    let m = Mem::default().with("dungeons/spiders.json", d);
    let report = with_mod(&m).unwrap().validate();
    assert_eq!(report.errors.len(), 1, "{report}");
    let issue = &report.errors[0];
    assert_eq!(issue.layer, "my_mod");
    assert_eq!(issue.file, "dungeons/spiders.json");
    assert_eq!(issue.key, "enemy_spawns[0].enemy");
    assert!(
        issue
            .to_string()
            .starts_with("[my_mod] dungeons/spiders.json @"),
        "{issue}"
    );
}

#[test]
fn later_mod_wins() {
    let ore = |xp| {
        let mut o = base_json("ores.json")["copper_ore"].clone();
        o["xp_per_ore"] = json!(xp);
        Mem::default().with("ores.json", json!({ "copper_ore": o }))
    };
    let (a, b) = (ore(1), ore(2));
    let c = Content::embedded_with(&[Layer::new("a", &a), Layer::new("b", &b)]).unwrap();
    assert_eq!(c.ores["copper_ore"].xp_per_ore, 2);
    assert_eq!(c.origin(Table::Ores, "copper_ore").unwrap().layer, 2);
    assert_eq!(c.layers().len(), 3);
}
