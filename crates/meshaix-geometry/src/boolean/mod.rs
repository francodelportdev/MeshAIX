mod manifold;

use std::error::Error;
use std::fmt;

use crate::Solid;

pub use manifold::ManifoldBackend;

/// Why solids could not be combined.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BooleanError {
    InvalidInput { reason: String },
    Failed { reason: String },
}

impl fmt::Display for BooleanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput { reason } => write!(f, "shape is not a valid solid: {reason}"),
            Self::Failed { reason } => write!(f, "could not cut the shape: {reason}"),
        }
    }
}

impl Error for BooleanError {}

/// Combines closed solids, hiding the library that does the work.
pub trait BooleanBackend {
    /// Removes from `base` the volume it shares with `tool`.
    fn subtract(&self, base: &Solid, tool: &Solid) -> Result<Solid, BooleanError>;
}
