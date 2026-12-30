//! Atomic replacement on the sidecar's own volume.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::thread;
use std::time::Duration;

use xxhash_rust::xxh3::xxh3_64;

use crate::{Error, Result};

/// Result of replacing the sidecar.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WriteOutcome {
    /// Fingerprint of the bytes written.
    pub hash: u64,
}

/// Writes and flushes a temporary file before atomically replacing the sidecar.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<WriteOutcome> {
    if fs::metadata(path).is_ok_and(|metadata| metadata.permissions().readonly()) {
        return Err(Error::ReadOnly {
            path: path.to_owned(),
            source: io::Error::new(io::ErrorKind::PermissionDenied, "read-only sidecar"),
        });
    }

    let mut temp_name = path.as_os_str().to_owned();
    temp_name.push(".tmp");
    let temp = Path::new(&temp_name);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(temp)
        .map_err(|source| write_error(path, source))?;
    let result = flush(&mut file, bytes);
    drop(file);

    if let Err(source) = result.and_then(|()| replace(temp, path)) {
        if let Err(cleanup) = fs::remove_file(temp) {
            tracing::debug!(path = %temp.display(), %cleanup, "sidecar temporary cleanup failed");
        }
        return Err(write_error(path, source));
    }

    Ok(WriteOutcome {
        hash: xxh3_64(bytes),
    })
}

fn flush(file: &mut File, bytes: &[u8]) -> io::Result<()> {
    file.write_all(bytes)?;
    file.sync_all()
}

fn replace(temp: &Path, target: &Path) -> io::Result<()> {
    for backoff in [15, 30, 60] {
        match fs::rename(temp, target) {
            Err(error) if cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33)) => {
                thread::sleep(Duration::from_millis(backoff));
            }
            result => return result,
        }
    }
    fs::rename(temp, target)
}

fn write_error(path: &Path, source: io::Error) -> Error {
    let path = path.to_owned();
    if source.kind() == io::ErrorKind::PermissionDenied
        || cfg!(windows) && source.raw_os_error() == Some(19)
    {
        Error::ReadOnly { path, source }
    } else {
        Error::Io { path, source }
    }
}
