//! Path-aware errors for parsing and sidecar storage.

use std::{io, path::PathBuf};

/// Failure reading, parsing or writing a sidecar.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The XML could not be parsed safely.
    #[error("malformed xmp at byte {position}: {message}")]
    Malformed {
        /// Byte position in the document.
        position: usize,
        /// Parser diagnostic.
        message: String,
    },
    /// A write-protected destination.
    #[error("sidecar is read-only: {path}")]
    ReadOnly {
        /// Path of the sidecar.
        path: PathBuf,
        /// Underlying I/O error.
        #[source]
        source: io::Error,
    },
    /// Another filesystem error.
    #[error("sidecar i/o at {path}: {source}")]
    Io {
        /// Path of the sidecar.
        path: PathBuf,
        /// Underlying I/O error.
        source: io::Error,
    },
}

/// Result of a sidecar operation.
pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn malformed(position: usize, message: &(impl ToString + ?Sized)) -> Error {
    Error::Malformed {
        position,
        message: message.to_string(),
    }
}
