#![forbid(unsafe_code)]

//! Idle Fantasy SDK facade: re-exports the workspace crates so clients depend on `sdk` alone.

pub use if_content as content;
pub use if_content::{Content, ContentError, ContentSource, ValidationIssue, ValidationReport};
pub use if_core::*;
