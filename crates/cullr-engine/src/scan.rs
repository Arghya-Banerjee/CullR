//! Extension-only scanning and directory summaries.

use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
};

use cullr_core::{FileFormat, NewEntry};
use walkdir::{DirEntry, WalkDir};

use crate::FolderInfo;

pub(crate) fn path_key(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/").to_lowercase()
}

pub(crate) fn scan(
    root: &Path,
    recursive: bool,
    mut visit: impl FnMut(NewEntry),
) -> io::Result<()> {
    if !fs::metadata(root)?.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotADirectory,
            "folder path is not a directory",
        ));
    }
    let depth = if recursive { usize::MAX } else { 1 };
    let mut sidecars = HashMap::<PathBuf, HashMap<String, PathBuf>>::new();
    for entry in WalkDir::new(root)
        .max_depth(depth)
        .follow_links(false)
        .into_iter()
        .filter_entry(allowed)
    {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) if error.path() == Some(root) => return Err(error.into()),
            Err(error) => {
                tracing::debug!(%error, "scan skipped an inaccessible path");
                continue;
            }
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let Some(format) = path.extension().and_then(FileFormat::from_extension) else {
            continue;
        };
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let Ok(modified) = metadata.modified() else {
            continue;
        };
        let parent = path.parent().unwrap_or(root);
        let folder = sidecars
            .entry(parent.to_owned())
            .or_insert_with(|| sidecar_names(parent));
        let sidecar = folder
            .get(&stem(path))
            .cloned()
            .unwrap_or_else(|| cullr_xmp::sidecar_path_for(path));
        visit(NewEntry {
            path: path.to_owned(),
            format,
            size: metadata.len(),
            modified,
            sidecar_path: sidecar,
        });
    }
    Ok(())
}

pub(crate) fn subfolders(root: &Path) -> io::Result<Vec<FolderInfo>> {
    let mut folders = Vec::new();
    for child in fs::read_dir(root)?.filter_map(std::result::Result::ok) {
        if !child.file_type().is_ok_and(|kind| kind.is_dir()) || !allowed_path(&child.path()) {
            continue;
        }
        let mut image_count = 0u32;
        let mut has_children = false;
        if let Ok(entries) = fs::read_dir(child.path()) {
            for nested in entries.filter_map(std::result::Result::ok) {
                if let Ok(kind) = nested.file_type() {
                    if kind.is_dir() && allowed_path(&nested.path()) {
                        has_children = true;
                    } else if kind.is_file()
                        && nested
                            .path()
                            .extension()
                            .and_then(FileFormat::from_extension)
                            .is_some()
                    {
                        image_count = image_count.saturating_add(1);
                    }
                }
            }
        }
        folders.push(FolderInfo {
            path: child.path(),
            name: child.file_name().to_string_lossy().into_owned(),
            image_count,
            has_children,
        });
    }
    folders.sort_unstable_by_key(|folder| folder.name.to_lowercase());
    Ok(folders)
}

fn allowed(entry: &DirEntry) -> bool {
    entry.depth() == 0 || !entry.file_type().is_dir() || allowed_path(entry.path())
}

pub(crate) fn allowed_path(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if name.starts_with('.')
        || ["$RECYCLE.BIN", "System Volume Information", "_Rejected"]
            .iter()
            .any(|excluded| name.eq_ignore_ascii_case(excluded))
    {
        return false;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;

        if fs::metadata(path).is_ok_and(|metadata| metadata.file_attributes() & 0x6 != 0) {
            return false;
        }
    }
    true
}

pub(crate) fn stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}

fn sidecar_names(directory: &Path) -> HashMap<String, PathBuf> {
    let mut names = HashMap::new();
    let Ok(entries) = fs::read_dir(directory) else {
        return names;
    };
    for entry in entries.filter_map(std::result::Result::ok) {
        let path = entry.path();
        if path
            .extension()
            .and_then(std::ffi::OsStr::to_str)
            .is_some_and(|extension| extension.eq_ignore_ascii_case("xmp"))
            && entry.file_type().is_ok_and(|kind| kind.is_file())
        {
            let existing: &mut PathBuf = names.entry(stem(&path)).or_insert_with(|| path.clone());
            if path < *existing {
                *existing = path;
            }
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_scope_and_reuses_case_variant_sidecars() {
        let temp = tempfile::tempdir().unwrap();
        for suffix in ["nested", "_Rejected", ".hidden"] {
            fs::create_dir(temp.path().join(suffix)).unwrap();
            fs::write(temp.path().join(suffix).join("shot.jpg"), []).unwrap();
        }
        for name in ["photo.ARW", "Photo.JPG", "PHOTO.XMP"] {
            fs::write(temp.path().join(name), []).unwrap();
        }
        let mut files = Vec::new();
        scan(temp.path(), false, |file| files.push(file)).unwrap();
        assert_eq!(files.len(), 2);
        assert!(
            files
                .iter()
                .all(|file| file.sidecar_path.ends_with("PHOTO.XMP"))
        );
        files.clear();
        scan(temp.path(), true, |file| files.push(file)).unwrap();
        assert_eq!(files.len(), 3);
    }
}
