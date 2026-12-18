//! Pack discovery and selection over content roots (ADR 0011, `PackSet`).

use std::borrow::Cow;
use std::collections::BTreeMap;

use if_content::{
    ContentError, ContentSource, DirSource, EXAMPLE, PackKind, PackSet, Selection, SourceError,
};

/// An in-memory content root: a folder of pack folders.
#[derive(Default)]
struct Root(BTreeMap<String, String>);

impl Root {
    fn pack(mut self, id: &str, kind: &str, extra: &str) -> Self {
        self.0.insert(
            format!("{id}/content.index.toml"),
            format!(
                "id = \"{id}\"\nname = \"{id}\"\nversion = \"1\"\nkind = \"{kind}\"\nformat = {{ min = 1, max = 1 }}\n{extra}"
            ),
        );
        self
    }

    fn file(mut self, path: &str, text: &str) -> Self {
        self.0.insert(path.to_owned(), text.to_owned());
        self
    }
}

impl ContentSource for Root {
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

fn dep(id: &str, optional: bool) -> String {
    format!("[[depends]]\nid = \"{id}\"\noptional = {optional}\n")
}

fn ids(set: &PackSet<'_>, selection: &Selection) -> Result<Vec<String>, ContentError> {
    Ok(set
        .resolve(selection)?
        .into_iter()
        .map(|p| p.id.clone())
        .collect())
}

#[test]
fn packs_are_found_in_every_root_and_the_example_is_added() {
    let builtin = Root::default().pack("base_a", "base", "");
    let mods = Root::default()
        .pack("m1", "mod", "")
        .file("content.toml", "base = \"base_a\"")
        .file("_disabled/content.index.toml", "broken")
        .file(".build/m1.ifpack", "");
    let set = PackSet::discover(&[&builtin, &mods]).unwrap();
    let found: Vec<(&str, PackKind)> = set.packs().map(|p| (p.id.as_str(), p.kind)).collect();
    assert_eq!(
        found,
        [
            ("base_a", PackKind::Base),
            ("m1", PackKind::Mod),
            (EXAMPLE, PackKind::Base)
        ]
    );
}

#[test]
fn a_pack_id_twice_across_roots_is_an_error() {
    let a = Root::default().pack("m1", "mod", "");
    let b = Root::default().pack("m1", "mod", "");
    let err = PackSet::discover(&[&a, &b]).unwrap_err();
    assert!(
        matches!(&err, ContentError::DuplicatePack { id } if id == "m1"),
        "{err}"
    );
}

#[test]
fn a_folder_without_an_index_is_an_error_naming_it() {
    let root = Root::default().file("stray/data/x.json", "{}");
    let err = PackSet::discover(&[&root]).unwrap_err();
    assert!(
        matches!(&err, ContentError::MissingIndex { layer } if layer == "stray"),
        "{err}"
    );
}

#[test]
fn the_index_id_must_be_the_folder_name() {
    let root = Root::default().file(
        "folder/content.index.toml",
        "id = \"other\"\nname = \"x\"\nversion = \"1\"\nkind = \"mod\"\nformat = { min = 1, max = 1 }",
    );
    let err = PackSet::discover(&[&root]).unwrap_err();
    assert!(
        matches!(&err, ContentError::PackId { folder, id } if folder == "folder" && id == "other"),
        "{err}"
    );
}

#[test]
fn a_format_outside_the_declared_range_is_rejected() {
    let root = Root::default().file(
        "future/content.index.toml",
        "id = \"future\"\nname = \"x\"\nversion = \"1\"\nkind = \"mod\"\nformat = { min = 2, max = 9 }",
    );
    let err = PackSet::discover(&[&root]).unwrap_err();
    assert!(
        matches!(&err, ContentError::Format { layer, .. } if layer == "future"),
        "{err}"
    );
}

#[test]
fn the_default_base_is_the_only_real_base_else_the_example() {
    let none = Root::default().pack("m1", "mod", "");
    let set = PackSet::discover(&[&none]).unwrap();
    assert_eq!(ids(&set, &Selection::default()).unwrap(), [EXAMPLE, "m1"]);

    let one = Root::default().pack("base_a", "base", "");
    let set = PackSet::discover(&[&one]).unwrap();
    assert_eq!(ids(&set, &Selection::default()).unwrap(), ["base_a"]);

    let two = Root::default()
        .pack("base_a", "base", "")
        .pack("base_b", "base", "");
    let set = PackSet::discover(&[&two]).unwrap();
    let err = ids(&set, &Selection::default()).unwrap_err();
    assert!(
        matches!(&err, ContentError::AmbiguousBase { ids } if ids == "base_a, base_b"),
        "{err}"
    );
    let chosen = Selection {
        base: Some("base_b".into()),
        mods: None,
    };
    assert_eq!(ids(&set, &chosen).unwrap(), ["base_b"]);
}

#[test]
fn mods_load_after_their_dependencies_then_by_id() {
    let root = Root::default()
        .pack("base_a", "base", "")
        .pack("a_late", "mod", &dep("z_lib", false))
        .pack("z_lib", "mod", &dep("base_a", false))
        .pack("b_free", "mod", &dep("not_installed", true));
    let set = PackSet::discover(&[&root]).unwrap();
    assert_eq!(
        ids(&set, &Selection::default()).unwrap(),
        ["base_a", "b_free", "z_lib", "a_late"]
    );
}

#[test]
fn a_dependency_cycle_is_an_error() {
    let root = Root::default()
        .pack("base_a", "base", "")
        .pack("m1", "mod", &dep("m2", false))
        .pack("m2", "mod", &dep("m1", false));
    let set = PackSet::discover(&[&root]).unwrap();
    let err = ids(&set, &Selection::default()).unwrap_err();
    assert!(
        matches!(&err, ContentError::DependencyCycle { packs } if packs == "m1, m2"),
        "{err}"
    );
}

#[test]
fn a_missing_required_dependency_is_an_error() {
    let root =
        Root::default()
            .pack("base_a", "base", "")
            .pack("m1", "mod", &dep("not_installed", false));
    let set = PackSet::discover(&[&root]).unwrap();
    let err = ids(&set, &Selection::default()).unwrap_err();
    assert!(
        matches!(&err, ContentError::MissingDependency { layer, dependency }
            if layer == "m1" && dependency == "not_installed"),
        "{err}"
    );
}

#[test]
fn a_host_order_is_kept_but_must_load_dependencies_first() {
    let root = Root::default()
        .pack("base_a", "base", "")
        .pack("lib", "mod", "")
        .pack("m1", "mod", &dep("lib", false));
    let set = PackSet::discover(&[&root]).unwrap();
    let selection = |mods: &[&str]| Selection {
        base: Some("base_a".into()),
        mods: Some(mods.iter().map(|m| (*m).to_owned()).collect()),
    };
    assert_eq!(
        ids(&set, &selection(&["lib", "m1"])).unwrap(),
        ["base_a", "lib", "m1"]
    );
    assert!(matches!(
        ids(&set, &selection(&["m1", "lib"])).unwrap_err(),
        ContentError::MissingDependency { .. }
    ));
    assert!(matches!(
        ids(&set, &selection(&["nope"])).unwrap_err(),
        ContentError::UnknownPack { .. }
    ));
    assert!(matches!(
        ids(&set, &selection(&["base_a"])).unwrap_err(),
        ContentError::WrongKind { .. }
    ));
}

#[test]
fn the_selection_is_read_from_a_host_settings_file() {
    let selection: Selection =
        toml::from_str("base = \"android_base\"\nmods = [\"a\", \"b\"]").unwrap();
    assert_eq!(selection.base.as_deref(), Some("android_base"));
    assert_eq!(selection.mods.unwrap(), ["a", "b"]);
}

#[test]
fn the_sdk_content_root_loads_android_base_by_default() {
    let root = DirSource::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../content"));
    let set = PackSet::discover(&[&root]).unwrap();
    let mut found: Vec<&str> = set.packs().map(|p| p.id.as_str()).collect();
    found.sort_unstable();
    assert_eq!(found, ["android_base", EXAMPLE]);
    let c = set.load(&Selection::default()).unwrap();
    assert_eq!(c.base_namespace(), "android_base");
    assert_eq!(
        c,
        if_content::Content::from_dir(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../content/android_base"
        ))
        .unwrap()
    );
}

#[test]
fn a_mod_selected_twice_is_an_error() {
    let root = Root::default()
        .pack("base_a", "base", "")
        .pack("m1", "mod", "");
    let set = PackSet::discover(&[&root]).unwrap();
    let selection = Selection {
        base: Some("base_a".into()),
        mods: Some(vec!["m1".into(), "m1".into()]),
    };
    assert!(matches!(
        ids(&set, &selection).unwrap_err(),
        ContentError::RepeatedPack { ref id } if id == "m1"
    ));
}

#[test]
fn a_selected_optional_dependency_must_load_first() {
    let root = Root::default()
        .pack("base_a", "base", "")
        .pack("lib", "mod", "")
        .pack("m1", "mod", &dep("lib", true));
    let set = PackSet::discover(&[&root]).unwrap();
    let selection = |mods: &[&str]| Selection {
        base: Some("base_a".into()),
        mods: Some(mods.iter().map(|m| (*m).to_owned()).collect()),
    };
    assert_eq!(ids(&set, &selection(&["m1"])).unwrap(), ["base_a", "m1"]);
    assert_eq!(
        ids(&set, &selection(&["lib", "m1"])).unwrap(),
        ["base_a", "lib", "m1"]
    );
    assert!(matches!(
        ids(&set, &selection(&["m1", "lib"])).unwrap_err(),
        ContentError::MissingDependency { ref dependency, .. } if dependency == "lib"
    ));
}

#[test]
fn replace_paths_must_name_a_table_with_entries() {
    for name in ["pet_arena", "tower", "ore"] {
        let root = Root::default().pack("m1", "mod", &format!("replace_paths = [\"{name}\"]"));
        let err = PackSet::discover(&[&root]).unwrap_err();
        assert!(
            matches!(err, ContentError::Index { ref message, .. } if message.contains(name)),
            "{err}"
        );
    }
    let ok = Root::default().pack("m1", "mod", "replace_paths = [\"ores\", \"variables\"]");
    PackSet::discover(&[&ok]).unwrap();
}

/// A content root whose files can change after discovery.
struct Live(std::cell::RefCell<BTreeMap<String, String>>);

impl ContentSource for Live {
    fn read(&self, path: &str) -> Result<Cow<'static, str>, SourceError> {
        self.0
            .borrow()
            .get(path)
            .map(|t| Cow::Owned(t.clone()))
            .ok_or(SourceError::Missing)
    }

    fn files(&self) -> Result<Vec<String>, SourceError> {
        Ok(self.0.borrow().keys().cloned().collect())
    }
}

#[test]
fn a_pack_changed_after_discovery_is_not_loaded() {
    let root = Live(std::cell::RefCell::new(
        Root::default().pack("m1", "mod", "").0,
    ));
    let set = PackSet::discover(&[&root]).unwrap();
    let selection = Selection {
        base: Some(EXAMPLE.into()),
        mods: Some(vec!["m1".into()]),
    };
    set.load(&selection).unwrap();
    root.0.borrow_mut().insert(
        "m1/content.index.toml".into(),
        "id = \"m1\"\nname = \"m1\"\nversion = \"2\"\nkind = \"base\"\nformat = { min = 1, max = 1 }\n"
            .into(),
    );
    let err = set.load(&selection).unwrap_err();
    assert!(
        matches!(err, ContentError::PackChanged { ref id } | ContentError::WrongKind { ref id, .. } if id == "m1"),
        "{err}"
    );
    root.0.borrow_mut().insert(
        "m1/content.index.toml".into(),
        "id = \"m1\"\nname = \"m1\"\nversion = \"2\"\nkind = \"mod\"\nformat = { min = 1, max = 1 }\n"
            .into(),
    );
    assert!(matches!(
        set.load(&selection).unwrap_err(),
        ContentError::PackChanged { ref id } if id == "m1"
    ));
}
