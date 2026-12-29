//! Conventional sidecar paths.

use std::path::{Path, PathBuf};

/// Returns the conventional sidecar path. The scanner may supply an existing
/// sidecar with different letter case on a case-insensitive filesystem.
pub fn sidecar_path_for(image: &Path) -> PathBuf {
    image.with_extension("xmp")
}
