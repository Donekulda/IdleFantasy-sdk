//! `variables.json` and `curves.json`: named numbers and named shapes that other content refers to.

use serde::{Deserialize, Serialize};

use crate::id::VariableId;

/// A number written in content: a literal, or a reference to `variables.json` (no arithmetic).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Num {
    Lit(f64),
    Var { var: VariableId },
}

/// One entry of `variables.json`. A value may refer to another variable; chains are followed to the number.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VariableData {
    pub value: Num,
    /// Author-facing English, never shown to players.
    pub doc: String,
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
