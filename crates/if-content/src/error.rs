use std::fmt;

/// A failure to find or load content. `layer` is the id of the pack the problem is in (see [`Layer`](crate::Layer)).
#[derive(Debug, thiserror::Error)]
pub enum ContentError {
    #[error("[{layer}] content file `{path}` is missing")]
    Missing { layer: String, path: String },
    #[error("[{layer}] content file `{path}` is not valid: {source}")]
    Parse {
        layer: String,
        path: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("[{layer}] cannot read content file `{path}`: {message}")]
    Io {
        layer: String,
        path: String,
        message: String,
    },
    /// The same id twice in the files of one table in one pack (or twice in one define section of a file).
    #[error("[{layer}] duplicate key `{key}` in `{path}`")]
    DuplicateKey {
        layer: String,
        path: String,
        key: String,
    },
    /// An entry that also carries its id in a field (`name`, `id`, `key`) names a different id there.
    #[error("[{layer}] entry `{key}` in `{path}` names itself `{inner}`")]
    KeyMismatch {
        layer: String,
        path: String,
        key: String,
        inner: String,
    },
    /// A `.json` file under `data/` that no table reads and no ignore pattern covers (a typo, a stray file).
    #[error(
        "[{layer}] unknown content file `{path}` (not `data/<ns>/<table>/<file>.json`; ignore it in `content.index.toml`)"
    )]
    UnknownFile { layer: String, path: String },
    /// A pack folder without `content.index.toml`.
    #[error("[{layer}] `content.index.toml` is missing")]
    MissingIndex { layer: String },
    #[error("[{layer}] `content.index.toml` is not valid: {message}")]
    Index { layer: String, message: String },
    /// The index `id` differs from the pack folder name.
    #[error("pack folder `{folder}` declares the id `{id}`; the folder name is the pack id")]
    PackId { folder: String, id: String },
    #[error(
        "[{layer}] is written for content format {min}..={max}; this SDK reads format {supported}"
    )]
    Format {
        layer: String,
        min: u32,
        max: u32,
        supported: u32,
    },
    #[error("pack `{id}` is found in more than one place")]
    DuplicatePack { id: String },
    #[error("no base pack is available")]
    NoBase,
    #[error("several base packs are available ({ids}); the host must choose one")]
    AmbiguousBase { ids: String },
    #[error("pack `{id}` is not available")]
    UnknownPack { id: String },
    #[error("pack `{id}` is not a {expected} pack")]
    WrongKind { id: String, expected: &'static str },
    #[error("[{layer}] needs pack `{dependency}` loaded before it")]
    MissingDependency { layer: String, dependency: String },
    #[error("packs depend on each other in a cycle: {packs}")]
    DependencyCycle { packs: String },
    #[error("pack `{id}` is selected more than once")]
    RepeatedPack { id: String },
    #[error("pack `{id}` changed since it was discovered; discover the packs again")]
    PackChanged { id: String },
}

/// One problem found by [`Content::validate`](crate::Content::validate).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    /// Pack the offending entry comes from (the last pack that defined it).
    pub layer: String,
    /// Content file the offending entry lives in (e.g. `data/android_base/dungeons/spider_den.json`).
    pub file: String,
    /// Path of the offending entry inside the file (e.g. `enemy_spawns[2].enemy`).
    pub key: String,
    pub message: String,
}

impl fmt::Display for ValidationIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{}] {} @ {}: {}",
            self.layer, self.file, self.key, self.message
        )
    }
}

/// Result of [`Content::validate`](crate::Content::validate). Errors make content unusable (a broken
/// reference); warnings are tolerated at runtime and for mods, while CI rejects them for the shipped base.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValidationReport {
    pub errors: Vec<ValidationIssue>,
    pub warnings: Vec<ValidationIssue>,
}

impl ValidationReport {
    /// No errors (warnings allowed).
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }

    /// Neither errors nor warnings: the bar for the shipped base content.
    pub fn is_clean(&self) -> bool {
        self.errors.is_empty() && self.warnings.is_empty()
    }
}

impl fmt::Display for ValidationReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{} errors, {} warnings",
            self.errors.len(),
            self.warnings.len()
        )?;
        for e in &self.errors {
            writeln!(f, "error: {e}")?;
        }
        for w in &self.warnings {
            writeln!(f, "warning: {w}")?;
        }
        Ok(())
    }
}
