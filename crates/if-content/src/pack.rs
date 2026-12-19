//! Content packs (ADR 0011): self-describing content folders, discovered in one or more content roots and
//! loaded as a base pack with mods over it.
//!
//! A content root is a folder of packs; each subfolder is one pack and its name is the pack id. A pack declares
//! itself in [`INDEX`]. The SDK finds and orders packs ([`PackSet`]); the host decides which ones are active
//! ([`Selection`]).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::error::ContentError;
use crate::layer::Layer;
use crate::source::{ContentSource, SourceError};
use crate::table::Table;

/// The index file at the root of every pack.
pub const INDEX: &str = "content.index.toml";

/// The content format this SDK reads. A pack lists the formats it is written for in `format = { min, max }`.
pub const FORMAT: u32 = 1;

/// The id of the example pack embedded in the SDK: the documented sample and the fallback base.
pub const EXAMPLE: &str = "example";

/// Whether a pack is a complete game (`base`) or loads over one (`mod`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackKind {
    Base,
    Mod,
}

/// The content formats a pack is written for, inclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormatRange {
    pub min: u32,
    pub max: u32,
}

impl FormatRange {
    pub fn contains(self, format: u32) -> bool {
        (self.min..=self.max).contains(&format)
    }
}

/// A pack another pack needs loaded before it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dependency {
    pub id: String,
    /// An optional dependency only orders the packs when both are active.
    #[serde(default)]
    pub optional: bool,
}

/// `content.index.toml`: what a pack says about itself. Unknown keys are ignored, as everywhere in content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackInfo {
    /// Equal to the pack's folder name; also the namespace of its own data (`data/<id>/`).
    pub id: String,
    pub name: String,
    pub version: String,
    pub kind: PackKind,
    pub format: FormatRange,
    /// The SDK versions the pack is written for (a version pattern, informational).
    #[serde(default)]
    pub sdk: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    /// A pack-relative image shown by pack pickers.
    #[serde(default)]
    pub picture: Option<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub depends: Vec<Dependency>,
    /// Tables (by name, `quests`, `variables`) whose entries from earlier packs this pack drops before its own
    /// load.
    #[serde(default)]
    pub replace_paths: Vec<String>,
    /// Extra ignore patterns (see the design doc); `.*`, `_*` and the index are always ignored.
    #[serde(default)]
    pub ignore: Vec<String>,
}

impl PackInfo {
    /// Parses an index. `folder` is the pack folder the index was found in, which the `id` must equal; the
    /// error label is the folder, or `"pack"` when the folder is unknown.
    pub fn parse(folder: Option<&str>, text: &str) -> Result<Self, ContentError> {
        let label = folder.unwrap_or("pack");
        let info: Self = toml::from_str(text).map_err(|e| ContentError::Index {
            layer: label.to_owned(),
            message: e.to_string(),
        })?;
        if let Some(folder) = folder
            && folder != info.id
        {
            return Err(ContentError::PackId {
                folder: folder.to_owned(),
                id: info.id,
            });
        }
        if !info.format.contains(FORMAT) {
            return Err(ContentError::Format {
                layer: info.id,
                min: info.format.min,
                max: info.format.max,
                supported: FORMAT,
            });
        }
        if let Some(name) = info
            .replace_paths
            .iter()
            .find(|n| Table::from_name(n).is_none_or(Table::is_single))
        {
            return Err(ContentError::Index {
                layer: info.id.clone(),
                message: format!(
                    "`replace_paths` names `{name}`, which is no table with entries \
                     (single objects such as `pet_arena` are replaced whole by supplying them)"
                ),
            });
        }
        Ok(info)
    }

    pub(crate) fn read(name: &str, source: &dyn ContentSource) -> Result<Self, ContentError> {
        let text = source.read(INDEX).map_err(|e| match e {
            SourceError::Missing => ContentError::MissingIndex {
                layer: name.to_owned(),
            },
            other @ SourceError::Io(_) => other.at(name, INDEX),
        })?;
        Self::parse(None, &text)
    }
}

/// Which packs a host wants active. `None` fields fall back to the default rule: the only base that is not the
/// example (or the example when there is none), and every mod, ordered by dependencies, then by id.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selection {
    #[serde(default)]
    pub base: Option<String>,
    /// The mods in load order (the last wins).
    #[serde(default)]
    pub mods: Option<Vec<String>>,
}

/// One pack inside a content root: the root's files under `<id>/`, seen from the pack folder.
struct PackDir<'a> {
    root: &'a dyn ContentSource,
    prefix: String,
    files: Vec<String>,
}

impl ContentSource for PackDir<'_> {
    fn read(&self, path: &str) -> Result<Cow<'static, str>, SourceError> {
        self.root.read(&format!("{}{path}", self.prefix))
    }

    fn files(&self) -> Result<Vec<String>, SourceError> {
        Ok(self.files.clone())
    }
}

struct Found<'a> {
    info: PackInfo,
    source: Box<dyn ContentSource + 'a>,
}

/// Every pack found in a list of content roots, ready to be selected and loaded.
pub struct PackSet<'a> {
    packs: Vec<Found<'a>>,
}

impl std::fmt::Debug for PackSet<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.packs()).finish()
    }
}

impl<'a> PackSet<'a> {
    /// Finds the packs of every root (for example the built-in packs, then the user's mods folder). Every
    /// subfolder of a root must be a pack, except hidden and `_`-prefixed ones; files at the top of a root are
    /// left to the host. A pack id found twice is an error. With the `embedded-content` feature the embedded
    /// [`EXAMPLE`] pack is added unless a root carries a pack of that id.
    pub fn discover(roots: &[&'a dyn ContentSource]) -> Result<Self, ContentError> {
        let mut packs: Vec<Found<'a>> = Vec::new();
        for &root in roots {
            let mut folders: BTreeMap<&str, Vec<String>> = BTreeMap::new();
            let files = root.files().map_err(|e| e.at("content root", ""))?;
            for file in &files {
                if let Some((folder, rest)) = file.split_once('/')
                    && !folder.starts_with(['.', '_'])
                {
                    folders.entry(folder).or_default().push(rest.to_owned());
                }
            }
            for (folder, files) in folders {
                if !files.iter().any(|f| f == INDEX) {
                    return Err(ContentError::MissingIndex {
                        layer: folder.to_owned(),
                    });
                }
                let source = PackDir {
                    root,
                    prefix: format!("{folder}/"),
                    files,
                };
                let text = source.read(INDEX).map_err(|e| e.at(folder, INDEX))?;
                let info = PackInfo::parse(Some(folder), &text)?;
                push(&mut packs, info, Box::new(source))?;
            }
        }
        #[cfg(feature = "embedded-content")]
        if !packs.iter().any(|p| p.info.id == EXAMPLE) {
            let source = crate::source::EmbeddedContent;
            let info = PackInfo::read(EXAMPLE, &source)?;
            push(&mut packs, info, Box::new(source))?;
        }
        Ok(Self { packs })
    }

    /// The packs found, in discovery order.
    pub fn packs(&self) -> impl Iterator<Item = &PackInfo> {
        self.packs.iter().map(|p| &p.info)
    }

    /// The active packs for `selection`, base first, then the mods in load order.
    pub fn resolve(&self, selection: &Selection) -> Result<Vec<&PackInfo>, ContentError> {
        Ok(self
            .resolve_indices(selection)?
            .into_iter()
            .map(|i| &self.packs[i].info)
            .collect())
    }

    /// Loads the packs [`resolve`](Self::resolve) picks for `selection`. A pack whose index changed since
    /// discovery is an error ([`ContentError::PackChanged`]): the selection was made on what discovery saw, so
    /// the host discovers again and selects anew.
    pub fn load(&self, selection: &Selection) -> Result<Content, ContentError> {
        let order = self.resolve_indices(selection)?;
        let layers: Vec<Layer<'_>> = order
            .iter()
            .map(|&i| Layer::new(&self.packs[i].info.id, &*self.packs[i].source))
            .collect();
        let content = Content::load(layers[0], &layers[1..])?;
        if let Some(&i) = order
            .iter()
            .zip(content.packs())
            .find(|&(&i, loaded)| *loaded != self.packs[i].info)
            .map(|(i, _)| i)
        {
            return Err(ContentError::PackChanged {
                id: self.packs[i].info.id.clone(),
            });
        }
        Ok(content)
    }

    fn find(&self, id: &str) -> Result<usize, ContentError> {
        self.packs
            .iter()
            .position(|p| p.info.id == id)
            .ok_or_else(|| ContentError::UnknownPack { id: id.to_owned() })
    }

    fn of_kind(&self, id: &str, kind: PackKind) -> Result<usize, ContentError> {
        let i = self.find(id)?;
        if self.packs[i].info.kind == kind {
            Ok(i)
        } else {
            Err(ContentError::WrongKind {
                id: id.to_owned(),
                expected: match kind {
                    PackKind::Base => "base",
                    PackKind::Mod => "mod",
                },
            })
        }
    }

    fn default_base(&self) -> Result<usize, ContentError> {
        let bases: Vec<usize> = (0..self.packs.len())
            .filter(|&i| self.packs[i].info.kind == PackKind::Base)
            .collect();
        let real: Vec<usize> = bases
            .iter()
            .copied()
            .filter(|&i| self.packs[i].info.id != EXAMPLE)
            .collect();
        match real.as_slice() {
            [one] => Ok(*one),
            [] => bases.first().copied().ok_or(ContentError::NoBase),
            many => Err(ContentError::AmbiguousBase {
                ids: many
                    .iter()
                    .map(|&i| self.packs[i].info.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            }),
        }
    }

    fn resolve_indices(&self, selection: &Selection) -> Result<Vec<usize>, ContentError> {
        let base = match &selection.base {
            Some(id) => self.of_kind(id, PackKind::Base)?,
            None => self.default_base()?,
        };
        let mods = match &selection.mods {
            Some(ids) => {
                let mut seen = BTreeSet::new();
                if let Some(id) = ids.iter().find(|id| !seen.insert(id.as_str())) {
                    return Err(ContentError::RepeatedPack { id: id.clone() });
                }
                let mods = ids
                    .iter()
                    .map(|id| self.of_kind(id, PackKind::Mod))
                    .collect::<Result<Vec<_>, _>>()?;
                self.check_given_order(base, &mods)?;
                mods
            }
            None => self.dependency_order(base)?,
        };
        Ok(std::iter::once(base).chain(mods).collect())
    }

    /// A host-given order must load every required dependency before the pack that needs it, and every
    /// selected optional dependency too.
    fn check_given_order(&self, base: usize, mods: &[usize]) -> Result<(), ContentError> {
        let selected: BTreeSet<&str> = mods
            .iter()
            .map(|&m| self.packs[m].info.id.as_str())
            .collect();
        let mut loaded: BTreeSet<&str> = BTreeSet::from([self.packs[base].info.id.as_str()]);
        for &m in mods {
            let info = &self.packs[m].info;
            if let Some(dep) = info.depends.iter().find(|d| {
                (!d.optional || selected.contains(d.id.as_str())) && !loaded.contains(d.id.as_str())
            }) {
                return Err(ContentError::MissingDependency {
                    layer: info.id.clone(),
                    dependency: dep.id.clone(),
                });
            }
            loaded.insert(&info.id);
        }
        Ok(())
    }

    /// Every mod, dependencies first, ties broken by id.
    fn dependency_order(&self, base: usize) -> Result<Vec<usize>, ContentError> {
        let base_id = self.packs[base].info.id.as_str();
        let mods: BTreeMap<&str, usize> = (0..self.packs.len())
            .filter(|&i| self.packs[i].info.kind == PackKind::Mod)
            .map(|i| (self.packs[i].info.id.as_str(), i))
            .collect();
        let mut waiting: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for (&id, &i) in &mods {
            let mut needs = BTreeSet::new();
            for dep in &self.packs[i].info.depends {
                if mods.contains_key(dep.id.as_str()) {
                    needs.insert(dep.id.as_str());
                } else if !dep.optional && dep.id != base_id {
                    return Err(ContentError::MissingDependency {
                        layer: id.to_owned(),
                        dependency: dep.id.clone(),
                    });
                }
            }
            waiting.insert(id, needs);
        }
        let mut order = Vec::with_capacity(mods.len());
        while !waiting.is_empty() {
            let Some(next) = waiting
                .iter()
                .find(|(_, needs)| needs.is_empty())
                .map(|(&id, _)| id)
            else {
                return Err(ContentError::DependencyCycle {
                    packs: waiting.keys().copied().collect::<Vec<_>>().join(", "),
                });
            };
            waiting.remove(next);
            for needs in waiting.values_mut() {
                needs.remove(next);
            }
            order.push(mods[next]);
        }
        Ok(order)
    }
}

fn push<'a>(
    packs: &mut Vec<Found<'a>>,
    info: PackInfo,
    source: Box<dyn ContentSource + 'a>,
) -> Result<(), ContentError> {
    if packs.iter().any(|p| p.info.id == info.id) {
        return Err(ContentError::DuplicatePack { id: info.id });
    }
    packs.push(Found { info, source });
    Ok(())
}
