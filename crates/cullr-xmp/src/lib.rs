//! Namespace-aware XMP parsing, field-level merging and atomic sidecar writes.
//!
//! Scheduling, image decoding and presentation belong to the callers.

#![forbid(unsafe_code)]

use std::{fs, io, path::Path};

mod atomic;
mod document;
mod error;
mod model;
mod parse;
mod patch;
mod render;
mod sidecar;
mod write;

pub use atomic::{WriteOutcome, write_atomic};
pub use error::{Error, Result};
pub use model::{LangAlt, XmpData};
pub use parse::parse_xmp;
pub use patch::XmpPatch;
pub use render::render_new;
pub use sidecar::sidecar_path_for;
pub use write::{Merged, merge_into};

/// Indicates whether an XMP patch updated the disk.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ApplyOutcome {
    /// Whether the file was written.
    pub written: bool,
    /// Hash of the bytes written, when a write occurred.
    pub hash: Option<u64>,
}

/// Reads and parses an existing sidecar, or returns None if absent.
pub fn read_sidecar(path: &Path) -> Result<Option<XmpData>> {
    read_bytes(path)?.as_deref().map(parse_xmp).transpose()
}

/// Reads the current sidecar, merges only changed fields and atomically saves it.
pub fn apply_patch(path: &Path, patch: &XmpPatch, toolkit: &str) -> Result<ApplyOutcome> {
    let unchanged = ApplyOutcome {
        written: false,
        hash: None,
    };
    if patch.is_empty() {
        return Ok(unchanged);
    }
    let bytes = match read_bytes(path)? {
        Some(bytes) => {
            let merged = merge_into(&bytes, patch, toolkit)?;
            if !merged.changed {
                return Ok(unchanged);
            }
            merged.bytes
        }
        None => render_new(patch, toolkit).into_bytes(),
    };
    let outcome = write_atomic(path, &bytes)?;
    Ok(ApplyOutcome {
        written: true,
        hash: Some(outcome.hash),
    })
}

fn read_bytes(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(Error::Io {
            path: path.to_owned(),
            source,
        }),
    }
}
