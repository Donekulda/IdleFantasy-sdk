use std::fmt;

/// A failure to load content files. Every variant names the layer (see [`Layer`](crate::Layer)).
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
    /// The same id twice in one list file of one layer.
    #[error("[{layer}] duplicate key `{key}` in `{path}`")]
    DuplicateKey {
        layer: String,
        path: String,
        key: String,
    },
    /// Two files of one folder family in one layer define the same `name`.
    #[error("[{layer}] `{key}` is defined by more than one file in `{dir}/`")]
    DuplicateName {
        layer: String,
        dir: String,
        key: String,
    },
    /// A `.json` file that no table reads and no ignore pattern covers (a typo, a stray file).
    #[error(
        "[{layer}] unknown content file `{path}` (not a content table; ignore it in `layer.json`)"
    )]
    UnknownFile { layer: String, path: String },
    #[error("[{layer}] `layer.json` is not valid: {source}")]
    Manifest {
        layer: String,
        #[source]
        source: serde_json::Error,
    },
}

/// One problem found by [`Content::validate`](crate::Content::validate).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    /// Layer the offending entry comes from (the last layer that defined it).
    pub layer: String,
    /// Content file the offending entry lives in (e.g. `dungeons/spider_den.json`).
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
