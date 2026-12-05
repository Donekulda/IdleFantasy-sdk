use std::fmt;

/// A failure to load content files.
#[derive(Debug, thiserror::Error)]
pub enum ContentError {
    #[error("content file `{path}` is missing")]
    Missing { path: String },
    #[error("content file `{path}` is not valid: {source}")]
    Parse {
        path: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("cannot read content file `{path}`: {message}")]
    Io { path: String, message: String },
    #[error("duplicate key `{key}` in `{path}`")]
    DuplicateKey { path: String, key: String },
}

/// One problem found by [`Content::validate`](crate::Content::validate).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    /// Content file the offending entry lives in (e.g. `dungeons/spider_den.json`).
    pub file: String,
    /// Path of the offending entry inside the file (e.g. `enemy_spawns[2].enemy`).
    pub key: String,
    pub message: String,
}

impl fmt::Display for ValidationIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} @ {}: {}", self.file, self.key, self.message)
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
