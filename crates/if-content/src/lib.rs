//! Static Idle Fantasy game data: typed JSON schema, loading and cross-reference validation.
//!
//! Content comes in packs (ADR 0011): folders with a `content.index.toml`, rule data under `data/<ns>/<table>/`.
//! A host finds the packs of its content roots with [`PackSet::discover`] and loads a base pack with mods over
//! it ([`PackSet::load`], [`Content::load`]). [`Content::embedded`] loads the `example` pack baked into the
//! crate, the fallback base. [`Content`] is immutable once loaded; share it as `Arc<Content>`. Call
//! [`Content::validate`] to check that every cross reference resolves.

mod content;
mod error;
mod gates;
mod id;
mod key_map;
mod layer;
mod legacy;
mod pack;
mod requirement;
pub mod schema;
mod source;
mod table;
mod traits;
mod validate;

pub use content::{Content, Origin};
pub use error::{ContentError, ValidationIssue, ValidationReport};
pub use id::{prefixed, qualify};
pub use key_map::KeyMap;
pub use layer::Layer;
pub use legacy::{DUNGEON_LEVEL_TOLERANCE, MONUMENT_FLAG, STORY_FLAG};
pub use pack::{
    Dependency, EXAMPLE, FORMAT, FormatRange, INDEX, PackInfo, PackKind, PackSet, Selection,
};
pub use requirement::{Explanation, Requirement, RequirementState};
pub use schema::*;
#[cfg(feature = "fs")]
pub use source::DirSource;
#[cfg(feature = "embedded-content")]
pub use source::EmbeddedContent;
pub use source::{ContentSource, SourceError};
pub use table::{DATA_DIR, DEFINES_DIR, Storage, Table};
pub use traits::{RejectedTrait, TRAIT_TAGS, Trait, Traits};
