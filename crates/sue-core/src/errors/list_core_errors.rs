use std::fmt;

use crate::EntityId;

/// Errors raised by the kernel: unknown layers and buffer invariants.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CoreError {
    /// A byte offset lies past the end of a buffer.
    OutOfBounds {
        /// Offending offset.
        offset: usize,
        /// Buffer length.
        len: usize,
    },
    /// A byte offset splits a UTF-8 code point.
    NotCharBoundary {
        /// Offending offset.
        offset: usize,
    },
    /// A component buffer violates its layout invariant.
    InvalidBuffer(&'static str),
    /// No layer has this id.
    UnknownId(EntityId),
    /// The id is already used by another layer.
    DuplicateId(EntityId),
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfBounds { offset, len } => {
                write!(f, "offset {offset} is out of bounds for length {len}")
            }
            Self::NotCharBoundary { offset } => {
                write!(f, "offset {offset} is not on a UTF-8 character boundary")
            }
            Self::InvalidBuffer(reason) => write!(f, "invalid buffer: {reason}"),
            Self::UnknownId(id) => write!(f, "no layer has the id {id}"),
            Self::DuplicateId(id) => write!(f, "the id {id} is already in use"),
        }
    }
}

impl std::error::Error for CoreError {}
