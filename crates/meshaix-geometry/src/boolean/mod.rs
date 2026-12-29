mod manifold;
mod surfaces;
mod timer;

use std::error::Error;
use std::fmt;

use crate::Solid;

pub use manifold::ManifoldBackend;

/// Why solids could not be combined.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BooleanError {
    InvalidInput { reason: String },
    Failed { reason: String },
    TimedOut,
}

impl fmt::Display for BooleanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput { reason } => write!(f, "shape is not a valid solid: {reason}"),
            Self::Failed { reason } => write!(f, "could not combine the shapes: {reason}"),
            Self::TimedOut => write!(f, "combining the shapes took too long"),
        }
    }
}

impl Error for BooleanError {}

/// Combines closed solids, hiding the library that does the work.
pub trait BooleanBackend {
    /// Joins solids into one.
    fn union(&self, solids: &[Solid]) -> Result<Solid, BooleanError>;

    /// Keeps the volume that every solid shares, which may be empty.
    fn intersect(&self, solids: &[Solid]) -> Result<Solid, BooleanError>;

    /// Removes every tool from `base`, which may leave nothing.
    fn subtract(&self, base: &Solid, tools: &[Solid]) -> Result<Solid, BooleanError>;
}
