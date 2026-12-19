//! Content layers: the packs being loaded, base first, each opened from its [`ContentSource`].

use std::collections::BTreeMap;

use crate::error::ContentError;
use crate::pack::{INDEX, PackInfo};
use crate::source::{ContentSource, SourceError};
use crate::table::{DATA_DIR, Storage, Table};

/// Patterns every pack ignores: hidden files and folders (`.build/`), `_`-prefixed drafts (`_dev/`) and the
/// index itself.
const DEFAULT_IGNORE: [&str; 3] = [".*", "_*", INDEX];

/// One pack to load: the base or a mod. `name` labels the pack in errors until its index is read; then the
/// index `id` does.
#[derive(Clone, Copy)]
pub struct Layer<'a> {
    name: &'a str,
    source: &'a dyn ContentSource,
}

impl<'a> Layer<'a> {
    /// A pack whose files `source` holds, relative to the pack folder (`content.index.toml`, `data/...`).
    pub fn new(name: &'a str, source: &'a dyn ContentSource) -> Self {
        Self { name, source }
    }
}

impl std::fmt::Debug for Layer<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Layer").field("name", &self.name).finish()
    }
}

/// A data file of a pack: the namespace folder it sits in and its pack-relative path.
pub(crate) struct DataFile {
    pub ns: String,
    pub path: String,
}

/// A pack opened for loading: its index read and its data files sorted by table.
pub(crate) struct OpenLayer<'a> {
    pub info: PackInfo,
    pub source: &'a dyn ContentSource,
    /// Data files per table, in path order; the define files under [`Table::Variables`].
    pub tables: BTreeMap<Table, Vec<DataFile>>,
    /// The first `.json` file under `data/` that no table reads.
    pub unknown: Option<String>,
}

impl<'a> OpenLayer<'a> {
    pub fn open(layer: Layer<'a>) -> Result<Self, ContentError> {
        let source = layer.source;
        let info = PackInfo::read(layer.name, source)?;
        let all = source
            .files()
            .map_err(|e: SourceError| e.at(&info.id, ""))?;
        let patterns: Vec<&str> = DEFAULT_IGNORE
            .into_iter()
            .chain(info.ignore.iter().map(String::as_str))
            .collect();
        let mut tables: BTreeMap<Table, Vec<DataFile>> = BTreeMap::new();
        let mut unknown = None;
        for path in all {
            if !path
                .strip_prefix(DATA_DIR)
                .is_some_and(|rest| rest.starts_with('/'))
                || patterns.iter().any(|p| ignores(p, &path))
                || !path.to_ascii_lowercase().ends_with(".json")
            {
                continue;
            }
            match Table::of_path(&path) {
                Some((ns, table)) => {
                    let ns = ns.to_owned();
                    tables.entry(table).or_default().push(DataFile { ns, path });
                }
                None => {
                    unknown.get_or_insert(path);
                }
            }
        }
        for files in tables.values_mut() {
            files.sort_by(|a, b| a.path.cmp(&b.path));
        }
        Ok(Self {
            info,
            source,
            tables,
            unknown,
        })
    }

    /// The data files of `table`; for any define section, every define file.
    pub fn files(&self, table: Table) -> &[DataFile] {
        let key = if table.storage() == Storage::Define {
            Table::Variables
        } else {
            table
        };
        self.tables.get(&key).map_or(&[], Vec::as_slice)
    }

    /// Whether this pack drops the earlier entries of `table` before loading its own.
    pub fn replaces(&self, table: Table) -> bool {
        self.info.replace_paths.iter().any(|p| p == table.name())
    }

    pub fn read(&self, path: &str) -> Result<std::borrow::Cow<'static, str>, ContentError> {
        self.source
            .read(path)
            .map_err(|e| e.at(&self.info.id, path))
    }
}

/// Whether the ignore `pattern` matches the layer-relative `path`.
///
/// A pattern ending in `/` matches a folder prefix (`drafts/`); a pattern containing `/` matches the whole path
/// (`dungeons/*.bak.json`); any other pattern matches any single path segment (`*.bak.json`, `.*`). `*` matches
/// any run of characters except `/`.
pub(crate) fn ignores(pattern: &str, path: &str) -> bool {
    if let Some(folder) = pattern.strip_suffix('/') {
        let depth = folder.split('/').count();
        let mut segments = path.split('/');
        let prefix: Vec<&str> = segments.by_ref().take(depth).collect();
        prefix.len() == depth
            && segments.next().is_some()
            && folder.split('/').zip(prefix).all(|(p, s)| wildcard(p, s))
    } else if pattern.contains('/') {
        wildcard(pattern, path)
    } else {
        path.split('/').any(|segment| wildcard(pattern, segment))
    }
}

/// `*`-only glob match (two pointers with backtracking); `*` never consumes `/`.
fn wildcard(pattern: &str, text: &str) -> bool {
    let (p, t) = (pattern.as_bytes(), text.as_bytes());
    let (mut pi, mut ti) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while ti < t.len() {
        if pi < p.len() && p[pi] == b'*' {
            star = Some((pi, ti));
            pi += 1;
        } else if pi < p.len() && p[pi] == t[ti] {
            pi += 1;
            ti += 1;
        } else if let Some((sp, st)) = star
            && t[st] != b'/'
        {
            star = Some((sp, st + 1));
            pi = sp + 1;
            ti = st + 1;
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|&c| c == b'*')
}

#[cfg(test)]
mod tests {
    use super::ignores;

    #[test]
    fn segment_patterns_match_any_segment() {
        assert!(ignores(".*", ".hidden/x.json"));
        assert!(ignores(".*", "dungeons/.x.json"));
        assert!(ignores("_*", "_draft.json"));
        assert!(ignores("*.bak.json", "dungeons/a.bak.json"));
        assert!(!ignores("*.bak.json", "dungeons/a.json"));
        assert!(ignores("content.index.toml", "content.index.toml"));
        assert!(!ignores("_*", "ores.json"));
    }

    #[test]
    fn folder_patterns_match_a_prefix() {
        assert!(ignores("drafts/", "drafts/ores.json"));
        assert!(ignores("drafts/", "drafts/deep/x.json"));
        assert!(!ignores("drafts/", "drafts"));
        assert!(!ignores("drafts/", "x/drafts/ores.json"));
        assert!(ignores("d*/", "dungeons/a.json"));
    }

    #[test]
    fn path_patterns_match_the_whole_path_and_star_stops_at_slash() {
        assert!(ignores("dungeons/*.json", "dungeons/a.json"));
        assert!(!ignores("dungeons/*.json", "dungeons/x/a.json"));
        assert!(!ignores("*/a.json", "x/y/a.json"));
        assert!(ignores("recipes/*", "recipes/smithing.json"));
    }
}
