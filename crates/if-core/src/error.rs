//! Error conventions of the rules crate.
//!
//! - Each module that can fail has its own `thiserror` enum. Errors are typed and carry what a client needs to
//!   explain them (`need`, `have`, the entry's ID), never display strings meant for players.
//! - [`CommandError`] is what a command returns; each module error folds into it with `#[from]`.
//! - A command validates first and mutates second, so an error leaves the state untouched.
//! - No `unwrap` on content or state lookups. Content is validated at load and state at snapshot load; `expect`
//!   with an invariant message is allowed only where that validation guarantees the entry exists.
//! - Diagnostics go through the `log` facade; the host attaches its own sink.

use thiserror::Error;

use crate::active::ActiveError;
use crate::state::StateError;

/// Why a command was refused. Variants arrive with the modules whose rules can refuse a command.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum CommandError {
    #[error(transparent)]
    State(#[from] StateError),
    #[error(transparent)]
    Active(#[from] ActiveError),
}
