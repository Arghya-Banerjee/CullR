//! Platform-specific volume discovery and safe move primitives.

use std::{
    io,
    path::{Component, Path, PathBuf},
};

use crate::DriveInfo;

#[cfg(windows)]
mod windows;

pub(crate) fn root(path: &Path) -> PathBuf {
    let mut components = path.components();
    match components.next() {
        Some(Component::Prefix(prefix)) => {
            let mut root = PathBuf::from(prefix.as_os_str());
            root.push("\\");
            root
        }
        Some(Component::RootDir) => PathBuf::from(std::path::MAIN_SEPARATOR.to_string()),
        _ => path.to_owned(),
    }
}

pub(crate) fn list_drives() -> Vec<DriveInfo> {
    #[cfg(windows)]
    {
        windows::drives()
    }
    #[cfg(not(windows))]
    {
        vec![volume(Path::new("/"))]
    }
}

pub(crate) fn volume(path: &Path) -> DriveInfo {
    let drive_root = root(path);
    #[cfg(windows)]
    {
        windows::volume(drive_root)
    }
    #[cfg(not(windows))]
    {
        DriveInfo {
            label: drive_root.display().to_string(),
            root: drive_root,
            kind: crate::DriveKind::Unknown,
            has_recycle_bin: false,
            read_only: false,
        }
    }
}

pub(crate) fn move_without_replacing(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        windows::move_without_replacing(from, to)
    }
    #[cfg(not(windows))]
    {
        std::fs::hard_link(from, to)?;
        if let Err(error) = std::fs::remove_file(from) {
            let _ = std::fs::remove_file(to);
            return Err(error);
        }
        Ok(())
    }
}
