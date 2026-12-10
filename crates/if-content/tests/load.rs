#![allow(
    clippy::disallowed_methods,
    reason = "tests build and edit content directories on disk"
)]

use if_content::{Content, ContentError, Stock};

fn embedded() -> Content {
    Content::embedded().unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn embedded_content_loads() {
    let c = embedded();
    assert_eq!(
        c.skills.values().filter(|s| s.gathering.is_some()).count(),
        7
    );
    assert_eq!(c.dungeons.len(), 37);
    assert_eq!(c.skilling_dungeons.len(), 10);
    assert_eq!(c.skills.len(), 8);
    assert_eq!(c.trade_routes.len(), 6);
    assert!(
        c.trade_routes
            .windows(2)
            .all(|w| w[0].level_required <= w[1].level_required)
    );
}

#[test]
fn embedded_content_validates() {
    // CI bar for the shipped base: no errors and no warnings.
    let report = embedded().validate();
    assert!(report.is_clean(), "{report}");
}

#[test]
fn from_dir_matches_embedded() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
    assert_eq!(Content::from_dir(dir).unwrap(), embedded());
}

#[test]
fn custom_source_is_accepted() {
    use if_content::{ContentSource, EmbeddedContent, SourceError};
    use std::borrow::Cow;

    /// Serves the embedded files but replaces one, as a client-side source would.
    struct Patched;
    impl ContentSource for Patched {
        fn read(&self, path: &str) -> Result<Cow<'static, str>, SourceError> {
            if path == "gems.json" {
                return Ok(Cow::Borrowed("{}"));
            }
            EmbeddedContent.read(path)
        }
        fn files(&self) -> Result<Vec<String>, SourceError> {
            EmbeddedContent.files()
        }
    }

    let c = Content::from_source(&Patched).unwrap();
    assert!(c.gems.is_empty());
    assert_eq!(c.ores, embedded().ores);
}

#[test]
fn marketplace_stock_is_number_or_unlimited() {
    let c = embedded();
    let stocks: Vec<Stock> = c
        .marketplace
        .values()
        .flat_map(|cat| cat.items.values().map(|i| i.stock))
        .collect();
    assert!(stocks.iter().any(|s| s.count().is_none()));
}

#[test]
fn validate_reports_file_and_key_of_a_broken_reference() {
    let mut c = embedded();
    let dungeon = c.dungeons.values_mut().next().unwrap();
    let file = format!("dungeons/{}.json", dungeon.name);
    dungeon.enemy_spawns[0].enemy = "no_such_enemy".into();
    dungeon.rare_drops.push(if_content::ChanceDrop {
        item: "no_such_item".into(),
        chance: 0.1,
    });

    let issues = c.validate().errors;
    assert_eq!(issues.len(), 2, "{issues:?}");
    assert!(issues.iter().all(|i| i.file == file && i.layer == "base"));
    assert!(
        issues
            .iter()
            .any(|i| i.key == "enemy_spawns[0].enemy" && i.message.contains("no_such_enemy"))
    );
    assert!(
        issues
            .iter()
            .any(|i| i.key.starts_with("rare_drops[") && i.message.contains("no_such_item"))
    );
}

#[test]
fn validate_catches_unknown_skill_and_dangling_quest_chain() {
    let mut c = embedded();
    let quest = c
        .quests
        .values_mut()
        .find(|q| q.requires_previous.is_none())
        .unwrap();
    quest.skill = "juggling".into();
    quest.requires_previous = Some("no_such_quest".into());
    let issues = c.validate().errors;
    assert!(issues.iter().any(|i| i.message.contains("juggling")));
    assert!(issues.iter().any(|i| i.message.contains("no_such_quest")));
}

#[cfg(test)]
mod loading_errors {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
        fs::create_dir_all(to).unwrap();
        for e in fs::read_dir(from).unwrap() {
            let e = e.unwrap();
            let target = to.join(e.file_name());
            if e.path().is_dir() {
                copy_dir(&e.path(), &target);
            } else {
                fs::copy(e.path(), target).unwrap();
            }
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("if-content-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        copy_dir(
            &PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../content")),
            &dir,
        );
        dir
    }

    #[test]
    fn missing_file_names_the_path() {
        let dir = scratch("missing");
        fs::remove_file(dir.join("ores.json")).unwrap();
        let err = Content::from_dir(&dir).unwrap_err();
        assert!(
            matches!(err, ContentError::Missing { ref layer, ref path } if path == "ores.json" && layer == "base"),
            "{err}"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_required_key_is_an_error_not_a_default() {
        let dir = scratch("required");
        let path = dir.join("ores.json");
        let text = fs::read_to_string(&path)
            .unwrap()
            .replace("\"xp_per_ore\"", "\"xp_per_ore_x\"");
        fs::write(&path, text).unwrap();
        let err = Content::from_dir(&dir).unwrap_err();
        assert!(
            matches!(err, ContentError::Parse { ref path, .. } if path == "ores.json"),
            "{err}"
        );
        assert!(err.to_string().contains("xp_per_ore"), "{err}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn duplicate_key_inside_a_file_is_an_error() {
        let dir = scratch("duplicate");
        let path = dir.join("ores.json");
        let text = fs::read_to_string(&path).unwrap();
        let first = text.find("\"copper_ore\"").unwrap();
        let text = format!(
            "{}\"copper_ore\": {{\"display_name\": \"x\", \"level_required\": 1, \"xp_per_ore\": 1, \"time_per_ore\": 1}},\n  {}",
            &text[..first],
            &text[first..]
        );
        fs::write(&path, text).unwrap();
        let err = Content::from_dir(&dir).unwrap_err();
        assert!(
            matches!(err, ContentError::Parse { ref path, .. } if path == "ores.json"),
            "{err}"
        );
        assert!(
            err.to_string().contains("duplicate key `copper_ore`"),
            "{err}"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn duplicate_key_in_a_nested_map_is_an_error() {
        let dir = scratch("duplicate-nested");
        let path = dir.join("recipes/smithing.json");
        let text = fs::read_to_string(&path).unwrap().replacen(
            "\"materials\": {",
            "\"materials\": {\"coal\": 1, \"coal\": 2, ",
            1,
        );
        fs::write(&path, text).unwrap();
        let err = Content::from_dir(&dir).unwrap_err();
        assert!(err.to_string().contains("duplicate key `coal`"), "{err}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn unknown_keys_are_ignored() {
        let dir = scratch("unknown");
        let path = dir.join("ores.json");
        let text = fs::read_to_string(&path).unwrap().replacen(
            "\"display_name\"",
            "\"future_field\": 1, \"display_name\"",
            1,
        );
        fs::write(&path, text).unwrap();
        Content::from_dir(&dir).unwrap();
        let _ = fs::remove_dir_all(dir);
    }
}
