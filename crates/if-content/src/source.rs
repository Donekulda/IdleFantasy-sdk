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
    /// Reads `path` under the root. A path that leads outside the root, through `..` or a symbolic link, is
    /// refused: content roots such as a mods folder may be written by someone the host does not trust.
    fn read(&self, path: &str) -> Result<Cow<'static, str>, SourceError> {
        let io = |e: std::io::Error| match e.kind() {
            std::io::ErrorKind::NotFound => SourceError::Missing,
            _ => SourceError::Io(e.to_string()),
        };
        let root = self.0.canonicalize().map_err(io)?;
        let real = self.0.join(path).canonicalize().map_err(io)?;
        if !real.starts_with(&root) {
            return Err(SourceError::Io(format!(
                "`{path}` leads outside the content root"
            )));
        }
        std::fs::read_to_string(real).map(Cow::Owned).map_err(io)
    }

    /// Every file under the root. A symbolic link is listed only when it is a file inside the root.
    fn files(&self) -> Result<Vec<String>, SourceError> {
        fn walk(
            root: &std::path::Path,
            dir: &std::path::Path,
            prefix: &str,
            out: &mut Vec<String>,
        ) -> std::io::Result<()> {
            for entry in std::fs::read_dir(dir)? {
                let entry = entry?;
                let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
                let kind = entry.file_type()?;
                if kind.is_symlink() {
                    // Only links to files inside the root: a linked folder could lead out or loop.
                    if entry
                        .path()
                        .canonicalize()
                        .is_ok_and(|real| real.starts_with(root) && real.is_file())
                    {
                        out.push(name);
                    }
                } else if kind.is_dir() {
                    walk(root, &entry.path(), &format!("{name}/"), out)?;
                } else {
                    out.push(name);
                }
            }
            Ok(())
        }
        let io = |e: std::io::Error| SourceError::Io(e.to_string());
        let root = self.0.canonicalize().map_err(io)?;
        let mut files = Vec::new();
        walk(&root, &root, "", &mut files).map_err(io)?;
        files.sort();
        Ok(files)
    }
}
