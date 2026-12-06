//! The Tower table (`tower.json`): shipped values, layering and validator rule V22.

use std::borrow::Cow;
use std::collections::BTreeMap;

use if_content::{
    Content, ContentSource, EmbeddedContent, Layer, SourceError, Table, TowerData, TowerScalingData,
};
use serde_json::{Value, json};

#[derive(Default)]
struct Mem(BTreeMap<String, String>);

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

fn base() -> Content {
    Content::embedded().unwrap()
}

#[test]
fn shipped_tower_matches_the_android_constants() {
    let t = &base().tower;
    assert_eq!(t.encounter_rate, 0.65);
    assert_eq!(
        (t.recommended_level.per_floor, t.recommended_level.cap),
        (2, 200)
    );
    let starts: Vec<u32> = t.tiers.iter().map(|tier| tier.from_floor).collect();
    assert_eq!(starts, [1, 21, 41, 61, 81, 101]);
    assert_eq!(
        t.scaling,
        TowerScalingData {
            start_floor: 100,
            end_floor: 250,
            hp_extra: 9.0,
            stat_extra: 0.3
        }
    );
    let first: Vec<(&str, u32)> = t.tiers[0]
        .enemy_spawns
        .iter()
        .map(|s| (s.enemy.as_str(), s.weight))
        .collect();
    assert_eq!(first, [("goblin", 40), ("skeleton", 30), ("zombie", 30)]);
    let distinct: std::collections::BTreeSet<_> = t
        .tiers
        .iter()
        .flat_map(|tier| &tier.enemy_spawns)
        .map(|s| s.enemy.as_str())
        .collect();
    assert_eq!(distinct.len(), 17);
}

#[test]
fn every_tier_weighs_to_one_hundred() {
    for (i, tier) in base().tower.tiers.iter().enumerate() {
        let total: u32 = tier.enemy_spawns.iter().map(|s| s.weight).sum();
        assert_eq!(total, 100, "tier {i}");
    }
}

#[test]
fn a_mod_replaces_the_whole_tower() {
    let mut tower = serde_json::to_value(&base().tower).unwrap();
    tower["encounter_rate"] = json!(0.5);
    tower["tiers"].as_array_mut().unwrap().truncate(2);
    let mut mem = Mem::default();
    mem.0.insert("tower.json".to_owned(), tower.to_string());
    let c = Content::embedded_with(&[Layer::new("my_mod", &mem)]).unwrap();
    assert_eq!(c.tower.encounter_rate, 0.5);
    assert_eq!(c.tower.tiers.len(), 2);
    assert_eq!(c.origin(Table::Tower, "").unwrap().layer, 1);
    assert!(c.validate().is_ok());
    let _: &TowerData = &c.tower;
}

fn errors_with(edit: impl FnOnce(&mut Value)) -> Vec<String> {
    let mut c = base();
    let mut v = serde_json::to_value(&c.tower).unwrap();
    edit(&mut v);
    c.tower = serde_json::from_value(v).unwrap();
    c.validate().errors.into_iter().map(|e| e.message).collect()
}

fn has(errors: &[String], needle: &str) -> bool {
    errors.iter().any(|m| m.contains(needle))
}

#[test]
fn tower_rules_reject_mistakes() {
    let e = errors_with(|v| v["tiers"][0]["from_floor"] = json!(2));
    assert!(has(&e, "must start at floor 1"), "{e:?}");

    let e = errors_with(|v| v["tiers"][2]["from_floor"] = json!(21));
    assert!(has(&e, "strictly increasing"), "{e:?}");

    let e = errors_with(|v| v["tiers"] = json!([]));
    assert!(has(&e, "must start at floor 1"), "{e:?}");

    let e = errors_with(|v| v["tiers"][1]["enemy_spawns"] = json!([]));
    assert!(has(&e, "at least one spawn"), "{e:?}");

    let e = errors_with(|v| v["tiers"][0]["enemy_spawns"][0]["enemy"] = json!("no_such_enemy"));
    assert!(has(&e, "unknown enemy `no_such_enemy`"), "{e:?}");

    let e = errors_with(|v| v["tiers"][0]["enemy_spawns"][0]["weight"] = json!(0));
    assert!(has(&e, "weight must be at least 1"), "{e:?}");

    let e = errors_with(|v| v["scaling"]["start_floor"] = json!(250));
    assert!(has(&e, "below `end_floor`"), "{e:?}");

    let e = errors_with(|v| v["scaling"]["hp_extra"] = json!(-1.0));
    assert!(has(&e, "finite number, not negative"), "{e:?}");

    for rate in [json!(0.0), json!(1.5)] {
        let e = errors_with(|v| v["encounter_rate"] = rate.clone());
        assert!(has(&e, "must be in (0, 1]"), "{e:?}");
    }

    let e = errors_with(|v| v["recommended_level"]["per_floor"] = json!(0));
    assert!(has(&e, "at least 1"), "{e:?}");
}

#[test]
fn the_tower_file_is_embedded() {
    assert!(EmbeddedContent.read("tower.json").is_ok());
}
