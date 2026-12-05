//! Where content files come from. Clients may implement [`ContentSource`] themselves (Android assets,
//! in-memory test data, a download); the crate ships the embedded set and, with `fs`, a directory source.

use std::borrow::Cow;

use crate::error::ContentError;

/// Read access to one content tree, addressed by `/`-separated paths relative to its root
/// (`ores.json`, `dungeons/spider_den.json`).
pub trait ContentSource {
    /// The text of one file; [`ContentError::Missing`] if it does not exist.
    fn read(&self, path: &str) -> Result<Cow<'static, str>, ContentError>;
    /// Sorted names of the `*.json` files directly inside `dir`.
    fn list(&self, dir: &str) -> Result<Vec<String>, ContentError>;
}

/// The content shipped with the crate (`sdk/content`, embedded at build time). Reading it copies nothing.
#[cfg(feature = "embedded-content")]
#[derive(Debug, Clone, Copy, Default)]
pub struct EmbeddedContent;

#[cfg(feature = "embedded-content")]
mod embedded_files {
    include!(concat!(env!("OUT_DIR"), "/embedded.rs"));
}

#[cfg(feature = "embedded-content")]
impl ContentSource for EmbeddedContent {
    fn read(&self, path: &str) -> Result<Cow<'static, str>, ContentError> {
        embedded_files::EMBEDDED_FILES
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, text)| Cow::Borrowed(*text))
            .ok_or_else(|| ContentError::Missing {
                path: path.to_owned(),
            })
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, ContentError> {
        let prefix = format!("{dir}/");
        Ok(embedded_files::EMBEDDED_FILES
            .iter()
            .filter_map(|(p, _)| p.strip_prefix(&prefix))
            .filter(|rest| !rest.contains('/'))
            .map(str::to_owned)
            .collect())
    }
}

/// A content tree on disk (mods, tests). File access is opt-in through the `fs` feature.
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
impl ContentSource for DirSource {
    fn read(&self, path: &str) -> Result<Cow<'static, str>, ContentError> {
        std::fs::read_to_string(self.0.join(path))
            .map(Cow::Owned)
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => ContentError::Missing {
                    path: path.to_owned(),
                },
                _ => ContentError::Io {
                    path: path.to_owned(),
                    message: e.to_string(),
                },
            })
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, ContentError> {
        let io = |e: std::io::Error| ContentError::Io {
            path: dir.to_owned(),
            message: e.to_string(),
        };
        let mut names = Vec::new();
        for entry in std::fs::read_dir(self.0.join(dir)).map_err(io)? {
            let name = entry
                .map_err(io)?
                .file_name()
                .to_string_lossy()
                .into_owned();
            if name.ends_with(".json") {
                names.push(name);
            }
        }
        names.sort();
        Ok(names)
    }
}
