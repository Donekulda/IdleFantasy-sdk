//! Where content files come from. Clients may implement [`ContentSource`] themselves (Android assets,
//! in-memory test data, a download); the crate ships the embedded set and, with `fs`, a directory source.

use std::borrow::Cow;

use crate::error::ContentError;

/// Read access to one content tree (a pack, or a content root of packs), addressed by `/`-separated paths
/// relative to its root (`content.index.toml`, `data/android_base/ores/ores.json`).
pub trait ContentSource {
    /// The text of one file; [`SourceError::Missing`] if it does not exist.
    fn read(&self, path: &str) -> Result<Cow<'static, str>, SourceError>;
    /// Every file of the tree, recursively, as sorted `/`-separated relative paths. Files that are not
    /// content (`README.md`, art) may be listed; the loader decides what it reads.
    fn files(&self) -> Result<Vec<String>, SourceError>;
}

/// A failure of a [`ContentSource`]; the loader adds the layer and path ([`ContentError`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceError {
    Missing,
    Io(String),
}

impl SourceError {
    pub(crate) fn at(self, layer: &str, path: &str) -> ContentError {
        let (layer, path) = (layer.to_owned(), path.to_owned());
        match self {
            Self::Missing => ContentError::Missing { layer, path },
            Self::Io(message) => ContentError::Io {
                layer,
                path,
                message,
            },
        }
    }
}

/// The `example` pack shipped with the crate (`sdk/content/example`, embedded at build time). Reading it copies
/// nothing.
#[cfg(feature = "embedded-content")]
#[derive(Debug, Clone, Copy, Default)]
pub struct EmbeddedContent;

#[cfg(feature = "embedded-content")]
mod embedded_files {
    include!(concat!(env!("OUT_DIR"), "/embedded.rs"));
}

#[cfg(feature = "embedded-content")]
impl ContentSource for EmbeddedContent {
    fn read(&self, path: &str) -> Result<Cow<'static, str>, SourceError> {
        embedded_files::EMBEDDED_FILES
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, text)| Cow::Borrowed(*text))
            .ok_or(SourceError::Missing)
    }

    fn files(&self) -> Result<Vec<String>, SourceError> {
        let mut files: Vec<String> = embedded_files::EMBEDDED_FILES
            .iter()
            .map(|(p, _)| (*p).to_owned())
            .collect();
        files.sort();
        Ok(files)
    }
}

/// A content tree on disk (a pack folder or a content root). File access is opt-in through the `fs` feature.
#[cfg(feature = "fs")]
#[derive(Debug, Clone)]
pub struct DirSource(std::path::PathBuf);

#[cfg(feature = "fs")]
impl DirSource {
    pub fn new(root: impl Into<std::path::PathBuf>) -> Self {
        Self(root.into())
    }
}

#[cfg(feature = "fs")]
#[allow(
    clippy::disallowed_methods,
    reason = "the opt-in `fs` feature is the one place the SDK reads a directory"
)]
impl ContentSource for DirSource {
    fn read(&self, path: &str) -> Result<Cow<'static, str>, SourceError> {
        std::fs::read_to_string(self.0.join(path))
            .map(Cow::Owned)
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => SourceError::Missing,
                _ => SourceError::Io(e.to_string()),
            })
    }

    fn files(&self) -> Result<Vec<String>, SourceError> {
        fn walk(dir: &std::path::Path, prefix: &str, out: &mut Vec<String>) -> std::io::Result<()> {
            for entry in std::fs::read_dir(dir)? {
                let entry = entry?;
                let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
                if entry.file_type()?.is_dir() {
                    walk(&entry.path(), &format!("{name}/"), out)?;
                } else {
                    out.push(name);
                }
            }
            Ok(())
        }
        let mut files = Vec::new();
        walk(&self.0, "", &mut files).map_err(|e| SourceError::Io(e.to_string()))?;
        files.sort();
        Ok(files)
    }
}
