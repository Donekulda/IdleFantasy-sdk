//! Test helpers: the `android_base` pack from disk, and an in-memory mod pack loaded over it.

#![allow(
    dead_code,
    reason = "each test binary uses a different part of the helpers"
)]
#![allow(
    clippy::disallowed_methods,
    reason = "test fixtures read the android_base pack from disk"
)]

use std::borrow::Cow;
use std::collections::BTreeMap;

use if_content::{Content, ContentError, ContentSource, DirSource, Layer, SourceError};
use serde_json::{Value, json};

/// The `android_base` pack folder.
pub const ANDROID_BASE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/android_base");

/// The `android_base` pack, the full game data the tests are written against.
pub fn android_base() -> Content {
    Content::from_dir(ANDROID_BASE).unwrap()
}

/// The merged entries of one `android_base` table, as JSON.
pub fn base_table(table: &str) -> Value {
    let dir = std::path::Path::new(ANDROID_BASE)
        .join("data/android_base")
        .join(table);
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    let mut all = serde_json::Map::new();
    for f in files {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
        all.extend(v.as_object().unwrap().clone());
    }
    Value::Object(all)
}

/// A define section of `android_base` (`pet_arena`, `variables`, ...), as JSON.
pub fn base_define(section: &str) -> Value {
    let dir = std::path::Path::new(ANDROID_BASE).join("data/android_base/defines");
    for e in std::fs::read_dir(dir).unwrap() {
        let v: Value =
            serde_json::from_str(&std::fs::read_to_string(e.unwrap().path()).unwrap()).unwrap();
        if let Some(s) = v.get(section) {
            return s.clone();
        }
    }
    panic!("no define section `{section}`")
}

/// An in-memory mod pack `my_mod`.
pub struct Mem(BTreeMap<String, String>);

impl Default for Mem {
    fn default() -> Self {
        Self::new()
    }
}

impl Mem {
    pub fn new() -> Self {
        Self(BTreeMap::new()).index(
            r#"id = "my_mod"
name = "My mod"
version = "1.0.0"
kind = "mod"
format = { min = 1, max = 1 }
"#,
        )
    }

    /// Replaces the index.
    pub fn index(self, toml: &str) -> Self {
        self.raw(if_content::INDEX, toml)
    }

    /// A JSON file at the pack-relative `path`.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "test helper: callers build the JSON inline"
    )]
    pub fn with(self, path: &str, value: Value) -> Self {
        self.raw(path, &value.to_string())
    }

    /// Any file at the pack-relative `path`.
    pub fn raw(mut self, path: &str, text: &str) -> Self {
        self.0.insert(path.to_owned(), text.to_owned());
        self
    }

    /// Entries (`id -> entry`) of `table` written into the base namespace, so bare ids override base entries.
    pub fn table(self, table: &str, entries: Value) -> Self {
        let path = format!("data/android_base/{table}/my_mod.json");
        self.with(&path, entries)
    }

    /// One define section (`pet_arena`, `variables`, `curves`, ...) in the base namespace.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "test helper: callers build the JSON inline"
    )]
    pub fn define(self, section: &str, value: Value) -> Self {
        let path = format!("data/android_base/defines/my_mod_{section}.json");
        self.with(&path, json!({ section: value }))
    }
}

impl Mem {
    /// `value` as the define section `name` when it is one, else as the entries of the table `name`.
    pub fn put(self, name: &str, value: Value) -> Self {
        match name {
            "pet_arena" | "house_tiles" | "tower" | "variables" | "curves" => {
                self.define(name, value)
            }
            _ => self.table(name, value),
        }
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

/// `android_base` with `mods` over it.
pub fn with_mods(mods: &[&Mem]) -> Result<Content, ContentError> {
    let base = DirSource::new(ANDROID_BASE);
    let layers: Vec<Layer<'_>> = mods.iter().map(|m| Layer::new("my_mod", *m)).collect();
    Content::load(Layer::new("android_base", &base), &layers)
}

/// `android_base` with the mod `m` over it.
pub fn with_mod(m: &Mem) -> Result<Content, ContentError> {
    with_mods(&[m])
}
