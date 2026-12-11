//! `variables.json` and `curves.json`: named numbers and named shapes that other content refers to.

use serde::{Deserialize, Serialize};

use crate::id::VariableId;
use crate::key_map::KeyMap;

/// A number written in content: a literal, or a reference to a numeric variable (no arithmetic).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Num {
    Lit(f64),
    Var { var: VariableId },
}

/// The block of `variables.json` a variable is written in, which is its type.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VarKind {
    #[default]
    Int,
    Float,
    Bool,
    String,
}

impl VarKind {
    /// Whether a variable of this kind may refer to one of kind `other`.
    pub fn accepts(self, other: Self) -> bool {
        self == other || (self == Self::Float && other == Self::Int)
    }
}

/// What a variable holds: a literal of its block's type, or a reference to another variable.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum VarValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    Var { var: VariableId },
}

/// One entry of `variables.json`. A value may refer to another variable; chains are followed to the literal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VariableData {
    pub value: VarValue,
    /// Author-facing English, never shown to players.
    pub doc: String,
    /// Set by the loader from the block the entry is in.
    #[serde(skip)]
    pub kind: VarKind,
}

/// The shape of one `variables.json` file: one block per type.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct VariablesFile {
    #[serde(default)]
    pub int: KeyMap<VariableId, Option<VariableData>>,
    #[serde(default)]
    pub float: KeyMap<VariableId, Option<VariableData>>,
    #[serde(default)]
    pub bool: KeyMap<VariableId, Option<VariableData>>,
    #[serde(default)]
    pub string: KeyMap<VariableId, Option<VariableData>>,
}

/// One entry of `curves.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CurveData {
    /// Author-facing English, never shown to players.
    pub doc: String,
    pub curve: CurveForm,
}

/// How a curve maps an argument `n` to a scale `s`. Forms use only `+ - * /`, so every platform agrees.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CurveForm {
    /// `s = coefficient * n * n`.
    Quadratic { coefficient: Num },
}
