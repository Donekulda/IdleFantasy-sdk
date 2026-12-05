#![forbid(unsafe_code)]

//! Static Idle Fantasy game data: typed JSON schema, loading and cross-reference validation.
//!
//! [`Content`] is immutable once loaded; share it as `Arc<Content>`. Load it with [`Content::embedded`]
//! (content baked in at build time), [`Content::from_source`] (any [`ContentSource`]) or, with the `fs`
//! feature, [`Content::from_dir`]. Call [`Content::validate`] to check that every cross reference resolves.

mod content;
mod error;
mod key_map;
pub mod schema;
mod source;
mod validate;

pub use content::Content;
pub use error::{ContentError, ValidationIssue, ValidationReport};
pub use key_map::KeyMap;
pub use schema::*;
pub use source::ContentSource;
#[cfg(feature = "fs")]
pub use source::DirSource;
#[cfg(feature = "embedded-content")]
pub use source::EmbeddedContent;
