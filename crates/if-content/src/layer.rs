//! Content layers: the base content and the mods loaded over it, each with an optional `layer.json` manifest.

use serde::Deserialize;

use crate::error::ContentError;
use crate::source::{ContentSource, SourceError};

/// The manifest file name at the root of a layer.
pub const MANIFEST: &str = "layer.json";

/// Patterns every layer ignores: hidden files and folders, `_`-prefixed drafts and the manifest itself.
const DEFAULT_IGNORE: [&str; 3] = [".*", "_*", MANIFEST];

/// One content tree to load: the base (SDK content) or a mod. `name` identifies the layer in errors and
/// provenance unless its manifest names it.
#[derive(Clone, Copy)]
pub struct Layer<'a> {
    name: &'a str,
    source: &'a dyn ContentSource,
}

impl<'a> Layer<'a> {
    pub fn new(name: &'a str, source: &'a dyn ContentSource) -> Self {
        Self { name, source }
    }
}

impl std::fmt::Debug for Layer<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Layer").field("name", &self.name).finish()
    }
}

/// What is known about a loaded layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerInfo {
    /// The manifest `name`, else the name the client gave the layer.
    pub name: String,
    pub version: Option<String>,
    /// Version of the content format; set by the base layer and recorded in saves.
    pub content_version: Option<u32>,
}

/// `layer.json`. Unknown keys are ignored, as everywhere in the content.
#[derive(Debug, Default, Deserialize)]
struct Manifest {
    name: Option<String>,
    version: Option<String>,
    content_version: Option<u32>,
    #[serde(default)]
    ignore: Vec<String>,
}

/// A layer opened for loading: its manifest read and its file list filtered by the ignore patterns.
pub(crate) struct OpenLayer<'a> {
    pub info: LayerInfo,
    pub source: &'a dyn ContentSource,
    /// Every file that is not ignored, sorted, `/`-separated.
    pub files: Vec<String>,
}

impl<'a> OpenLayer<'a> {
    pub fn open(layer: Layer<'a>) -> Result<Self, ContentError> {
        let source = layer.source;
        let at = |path: &str, e: SourceError| e.at(layer.name, path);
        let all = source.files().map_err(|e| at("", e))?;
        let manifest = if all.iter().any(|f| f == MANIFEST) {
            let text = source.read(MANIFEST).map_err(|e| at(MANIFEST, e))?;
            serde_json::from_str(&text).map_err(|e| ContentError::Manifest {
                layer: layer.name.to_owned(),
                source: e,
            })?
        } else {
            Manifest::default()
        };
        let patterns: Vec<&str> = DEFAULT_IGNORE
            .into_iter()
            .chain(manifest.ignore.iter().map(String::as_str))
            .collect();
        let files = all
            .into_iter()
            .filter(|f| !patterns.iter().any(|p| ignores(p, f)))
            .collect();
        Ok(Self {
            info: LayerInfo {
                name: manifest.name.unwrap_or_else(|| layer.name.to_owned()),
                version: manifest.version,
                content_version: manifest.content_version,
            },
            source,
            files,
        })
    }

    pub fn has(&self, path: &str) -> bool {
        self.files
            .binary_search_by(|f| f.as_str().cmp(path))
            .is_ok()
    }

    pub fn read(&self, path: &str) -> Result<std::borrow::Cow<'static, str>, ContentError> {
        self.source
            .read(path)
            .map_err(|e| e.at(&self.info.name, path))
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
        assert!(ignores("layer.json", "layer.json"));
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
