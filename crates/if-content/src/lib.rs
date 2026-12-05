#![forbid(unsafe_code)]

//! Static Idle Fantasy game data: typed JSON schema, loading and cross-reference validation.
//!
//! [`Content`] is immutable once loaded; share it as `Arc<Content>`. Load it with [`Content::embedded`]
//! (content baked in at build time), [`Content::from_source`] (any [`ContentSource`]) or, with the `fs`
//! feature, [`Content::from_dir`]. Mods load as further [`Layer`]s over the base ([`Content::load`],
//! [`Content::embedded_with`]). Call [`Content::validate`] to check that every cross reference resolves.

mod content;
mod error;
mod gates;
mod key_map;
mod layer;
mod legacy;
mod requirement;
pub mod schema;
mod source;
mod table;
mod traits;
mod validate;

pub use content::{Content, Origin};
pub use error::{ContentError, ValidationIssue, ValidationReport};
pub use key_map::KeyMap;
pub use layer::{Layer, LayerInfo};
pub use legacy::{DUNGEON_LEVEL_TOLERANCE, MONUMENT_FLAG, STORY_FLAG};
pub use requirement::{Explanation, Requirement, RequirementState};
pub use schema::*;
#[cfg(feature = "fs")]
pub use source::DirSource;
#[cfg(feature = "embedded-content")]
pub use source::EmbeddedContent;
pub use source::{ContentSource, SourceError};
pub use table::{Shape, Table};
pub use traits::{RejectedTrait, TRAIT_TAGS, Trait, Traits};
