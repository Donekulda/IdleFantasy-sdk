//! Requirement expressions, legacy conversion, requirement validation and traits.

use std::collections::{BTreeMap, BTreeSet};

use if_content::{Content, GuildId, QuestId, Requirement, RequirementState, SkillId, Table, Trait};
use serde_json::json;

fn req(v: serde_json::Value) -> Requirement {
    serde_json::from_value(v).unwrap_or_else(|e| panic!("{e}"))
}

fn base() -> Content {
    Content::embedded().unwrap()
}

#[derive(Default)]
struct Player {
    skills: BTreeMap<&'static str, u32>,
    flags: BTreeSet<&'static str>,
    entries: BTreeSet<(Table, &'static str)>,
    badges: u32,
}

impl RequirementState for Player {
    fn skill_level(&self, skill: &SkillId) -> u32 {
        self.skills.get(skill.as_str()).copied().unwrap_or(1)
    }
    fn total_level(&self) -> u32 {
        self.skills.values().sum()
    }
    fn combat_level(&self) -> u32 {
        self.skill_level(&SkillId::from("attack"))
    }
    fn guild_level(&self, guild: &GuildId) -> u32 {
        self.skill_level(&SkillId::from(guild.as_str())) / 10
    }
    fn has_flag(&self, flag: &str) -> bool {
        self.flags.contains(flag)
    }
    fn has_entry(&self, table: Table, key: &str) -> bool {
        self.entries.iter().any(|(t, k)| *t == table && *k == key)
    }
    fn badges(&self) -> u32 {
        self.badges
    }
}

fn flags(on: &[&'static str]) -> Player {
    Player {
        flags: on.iter().copied().collect(),
        ..Player::default()
    }
}

fn f(name: &str) -> serde_json::Value {
    json!({ "flag": name })
}

#[test]
fn bare_list_is_and_and_empty_is_always() {
    assert_eq!(req(json!([])), Requirement::always());
    assert!(req(json!([])).evaluate(&Player::default()));
    let r = req(json!([f("a"), f("b")]));
    assert!(matches!(r, Requirement::And(ref l) if l.len() == 2));
    assert!(r.evaluate(&flags(&["a", "b"])));
    assert!(!r.evaluate(&flags(&["a"])));
}

#[test]
fn boolean_operators() {
    let p = flags(&["a"]);
    let eval = |v| req(v).evaluate(&p);
    assert!(eval(json!({ "or": [f("a"), f("b")] })));
    assert!(!eval(json!({ "or": [] })));
    assert!(!eval(json!({ "not": f("a") })));
    assert!(eval(json!({ "not": { "not": f("a") } })));
    assert!(eval(json!({ "nand": [f("a"), f("b")] })));
    assert!(!eval(json!({ "nand": [f("a")] })));
    assert!(!eval(json!({ "nor": [f("a"), f("b")] })));
    assert!(eval(json!({ "nor": [f("b"), f("c")] })));
}

#[test]
fn xor_means_exactly_one() {
    let x = req(json!({ "xor": [f("a"), f("b"), f("c")] }));
    assert!(!x.evaluate(&flags(&[])));
    assert!(x.evaluate(&flags(&["b"])));
    assert!(!x.evaluate(&flags(&["a", "c"])));
    // Odd parity would accept three; exactly-one does not.
    assert!(!x.evaluate(&flags(&["a", "b", "c"])));
}

#[test]
fn thresholds() {
    let of = json!([f("a"), f("b"), f("c")]);
    let least = req(json!({ "at_least": { "n": 2, "of": of } }));
    let most = req(json!({ "at_most": { "n": 1, "of": of } }));
    assert!(!least.evaluate(&flags(&["a"])));
    assert!(least.evaluate(&flags(&["a", "c"])));
    assert!(most.evaluate(&flags(&[])));
    assert!(most.evaluate(&flags(&["b"])));
    assert!(!most.evaluate(&flags(&["a", "b"])));
    assert!(req(json!({ "at_least": { "n": 0, "of": [] } })).evaluate(&flags(&[])));
}

#[test]
fn leaves() {
    let mut p = Player::default();
    p.skills.insert("mining", 30);
    p.skills.insert("attack", 40);
    p.entries.insert((Table::Quests, "q1"));
    p.badges = 3;
    let eval = |v| req(v).evaluate(&p);
    assert!(eval(
        json!({ "skill_level": { "skill": "mining", "level": 30 } })
    ));
    assert!(!eval(
        json!({ "skill_level": { "skill": "mining", "level": 31 } })
    ));
    assert!(eval(json!({ "total_level": 70 })));
    assert!(eval(json!({ "combat_level": 40 })));
    assert!(eval(
        json!({ "guild_level": { "guild": "mining", "level": 3 } })
    ));
    assert!(eval(json!({ "entry": { "table": "quests", "key": "q1" } })));
    assert!(!eval(
        json!({ "entry": { "table": "dungeons", "key": "q1" } })
    ));
    assert!(eval(json!({ "badges": 3 })));
    assert!(!eval(json!({ "badges": 4 })));
}

#[test]
fn json_errors_are_readable() {
    let err = |v| {
        serde_json::from_value::<Requirement>(v)
            .unwrap_err()
            .to_string()
    };
    assert!(err(json!({ "maybe": [] })).contains("unknown variant `maybe`"));
    assert!(err(json!({ "flag": "a", "not": f("b") })).contains("exactly one key"));
    assert!(err(json!({})).contains("empty object"));
    assert!(
        err(json!({ "entry": { "table": "nope", "key": "x" } })).contains("unknown table `nope`")
    );
}

#[test]
fn json_round_trips() {
    let v = json!({ "or": [
        [{ "skill_level": { "skill": "mining", "level": 30 } }, { "not": f("x") }],
        { "at_most": { "n": 1, "of": [{ "entry": { "table": "quests", "key": "q" } }, { "badges": 2 }] } },
        { "guild_level": { "guild": "mages", "level": 2 } },
    ] });
    assert_eq!(serde_json::to_value(req(v.clone())).unwrap(), v);
}

#[test]
fn explain_reports_every_node() {
    let r = req(
        json!({ "or": [f("a"), [f("b"), { "skill_level": { "skill": "mining", "level": 5 } }]] }),
    );
    let e = r.explain(&flags(&["b"]));
    assert!(!e.passed);
    assert_eq!(e.node, "or");
    assert_eq!(e.children.len(), 2);
    assert_eq!(
        (e.children[0].node.as_str(), e.children[0].passed),
        ("flag a", false)
    );
    let and = &e.children[1];
    assert_eq!(and.node, "and");
    assert!(and.children[0].passed);
    assert_eq!(and.children[1].node, "skill_level mining >= 5");
    assert!(!and.children[1].passed);
}

#[test]
fn legacy_fields_are_folded() {
    let c = base();
    let ore = c.ores.values().find(|o| o.level_required > 1).unwrap();
    assert!(matches!(&ore.requires,
        Requirement::SkillLevel { skill, level } if skill == "mining" && *level == ore.level_required));
    let trivial = c.ores.values().find(|o| o.level_required <= 1).unwrap();
    assert!(trivial.requires.is_always());

    let quest = c
        .quests
        .values()
        .find(|q| q.requires_previous.is_some())
        .unwrap();
    let prev = quest.requires_previous.clone().unwrap();
    assert_eq!(
        quest.requires,
        Requirement::Entry {
            table: Table::Quests,
            key: prev.to_string()
        }
    );

    let serpent = &c.bosses["sea_serpent"];
    assert!(matches!(&serpent.requires, Requirement::And(l)
        if l.contains(&Requirement::Entry { table: Table::TownBuildings, key: "dock".into() })));
    let raid = c.bosses.values().find(|b| b.raid).unwrap();
    raid.requires
        .visit(&mut |r| assert!(!matches!(r, Requirement::CombatLevel(_))));

    let zone = c
        .pet_arena
        .zones
        .iter()
        .find(|z| z.badges_required > 0)
        .unwrap();
    assert_eq!(zone.requires, Requirement::Badges(zone.badges_required));

    let combat = c
        .daily_quests
        .iter()
        .find(|q| q.skill == "combat" && q.level_required > 1);
    if let Some(q) = combat {
        assert!(matches!(&q.requires, Requirement::Or(l) if l.len() == 6));
    }
}

#[test]
fn legacy_and_explicit_requires_combine() {
    let mut text: serde_json::Value =
        serde_json::from_str(include_str!("../../../content/ores.json")).unwrap();
    let key = text
        .as_object()
        .unwrap()
        .iter()
        .find(|(_, v)| v["level_required"].as_u64().unwrap_or(1) > 1)
        .map(|(k, _)| k.clone())
        .unwrap();
    text[&key]["requires"] = json!([f("vip")]);
    let only = |path: &str, v: serde_json::Value| {
        let mut m = BTreeMap::new();
        m.insert(path.to_owned(), v.to_string());
        m
    };
    let layer = Mem(only("ores.json", json!({ &key: text[&key] })));
    let c = Content::embedded_with(&[if_content::Layer::new("m", &layer)]).unwrap();
    let r = &c.ores[key.as_str()].requires;
    assert!(
        matches!(r, Requirement::And(l) if l.len() == 2 && l[0] == Requirement::Flag("vip".into()))
    );
}

#[test]
fn traits_are_folded_and_checked() {
    let c = base();
    let food = c
        .cooking_recipes
        .values()
        .find(|r| r.healing_value > 0)
        .unwrap();
    assert_eq!(food.traits.food(), Some(food.healing_value));
    let two = c.equipment.values().find(|e| e.two_handed).unwrap();
    assert!(two.traits.two_handed());

    let mut c = base();
    let (key, recipe) = c.cooking_recipes.iter_mut().next().unwrap();
    let key = key.clone();
    recipe.traits = serde_json::from_value(json!({
        "food": {},
        "spicy": { "level": 3 },
        "two_handed": {},
    }))
    .unwrap();
    assert_eq!(recipe.traits.known, vec![Trait::TwoHanded]);
    let errors = c.validate().errors;
    let ours: Vec<_> = errors
        .iter()
        .filter(|i| i.key.starts_with(key.as_str()))
        .collect();
    assert_eq!(ours.len(), 2, "{errors:?}");
    assert!(
        ours.iter()
            .any(|i| i.key == format!("{key}.traits.food") && i.message.contains("heals"))
    );
    assert!(
        ours.iter()
            .any(|i| i.key == format!("{key}.traits.spicy") && i.message.contains("unknown trait"))
    );
    assert!(
        ours.iter()
            .all(|i| i.file == "recipes/cooking.json" && i.layer == "base")
    );
}

#[test]
fn dangling_references_are_errors() {
    let mut c = base();
    let quest = c.quests.values_mut().next().unwrap();
    quest.requires = req(json!([
        { "entry": { "table": "dungeons", "key": "no_such_dungeon" } },
        { "skill_level": { "skill": "juggling", "level": 2 } },
        { "guild_level": { "guild": "jugglers", "level": 2 } },
        { "at_least": { "n": 3, "of": [f("a")] } },
        { "entry": { "table": "pet_arena", "key": "" } },
    ]));
    let errors = c.validate().errors;
    assert_eq!(errors.len(), 5, "{errors:?}");
    assert!(
        errors
            .iter()
            .all(|i| i.file == "quests.json" && i.key.ends_with(".requires"))
    );
    for needle in [
        "no_such_dungeon",
        "juggling",
        "jugglers",
        "never be met",
        "pet_arena",
    ] {
        assert!(
            errors.iter().any(|i| i.message.contains(needle)),
            "{needle}: {errors:?}"
        );
    }
}

#[test]
fn positive_cycle_is_an_error_and_names_the_path() {
    let mut c = base();
    let mut keys = c.quests.keys().cloned();
    let (a, b) = (keys.next().unwrap(), keys.next().unwrap());
    let to = |k: &QuestId| json!({ "entry": { "table": "quests", "key": k.as_str() } });
    c.quests.get_mut(&a).unwrap().requires = req(to(&b));
    // `not(not(x))` is a positive reference again.
    c.quests.get_mut(&b).unwrap().requires = req(json!({ "not": { "not": to(&a) } }));
    let errors = c.validate().errors;
    let cycles: Vec<_> = errors
        .iter()
        .filter(|i| i.message.contains("cycle"))
        .collect();
    assert_eq!(cycles.len(), 1, "{errors:?}");
    let m = &cycles[0].message;
    assert!(
        m.contains(&format!(
            "quests/{a} [base] -> quests/{b} [base] -> quests/{a} [base]"
        )),
        "{m}"
    );
}

#[test]
fn self_reference_and_xor_count_as_cycles() {
    let mut c = base();
    let mut keys = c.quests.keys().cloned();
    let (a, b) = (keys.next().unwrap(), keys.next().unwrap());
    let to = |k: &QuestId| json!({ "entry": { "table": "quests", "key": k.as_str() } });
    c.quests.get_mut(&a).unwrap().requires = req(to(&a));
    c.quests.get_mut(&b).unwrap().requires = req(json!({ "xor": [{ "not": to(&b) }, f("x")] }));
    let cycles = c
        .validate()
        .errors
        .into_iter()
        .filter(|i| i.message.contains("cycle"))
        .count();
    assert_eq!(cycles, 2);
}

#[test]
fn mutual_exclusion_is_allowed() {
    let mut c = base();
    let mut keys = c.quests.keys().cloned();
    let (a, b) = (keys.next().unwrap(), keys.next().unwrap());
    let to = |k: &QuestId| json!({ "entry": { "table": "quests", "key": k.as_str() } });
    c.quests.get_mut(&a).unwrap().requires = req(json!({ "not": to(&b) }));
    c.quests.get_mut(&b).unwrap().requires = req(json!({ "nor": [to(&a)] }));
    let d = c.dungeons.keys().next().unwrap().clone();
    c.dungeons.get_mut(&d).unwrap().requires = req(
        json!({ "at_most": { "n": 0, "of": [{ "entry": { "table": "dungeons", "key": d } }] } }),
    );
    assert!(c.validate().is_clean(), "{}", c.validate());
}

#[test]
fn cross_table_cycle_is_found() {
    let mut c = base();
    let q = c.quests.keys().next().unwrap().clone();
    let d = c.dungeons.keys().next().unwrap().clone();
    c.quests.get_mut(&q).unwrap().requires =
        req(json!({ "entry": { "table": "dungeons", "key": d } }));
    c.dungeons.get_mut(&d).unwrap().requires =
        req(json!({ "or": [{ "entry": { "table": "quests", "key": q } }] }));
    let errors = c.validate().errors;
    assert_eq!(
        errors
            .iter()
            .filter(|i| i.message.contains("cycle"))
            .count(),
        1,
        "{errors:?}"
    );
}

/// An in-memory layer.
struct Mem(BTreeMap<String, String>);

impl if_content::ContentSource for Mem {
    fn read(&self, path: &str) -> Result<std::borrow::Cow<'static, str>, if_content::SourceError> {
        self.0
            .get(path)
            .map(|t| std::borrow::Cow::Owned(t.clone()))
            .ok_or(if_content::SourceError::Missing)
    }
    fn files(&self) -> Result<Vec<String>, if_content::SourceError> {
        Ok(self.0.keys().cloned().collect())
    }
}
