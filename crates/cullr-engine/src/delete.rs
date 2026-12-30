//! Safe moves of an image group and sidecars that have no survivor.

use std::{
    collections::{BTreeSet, HashSet},
    fs, io,
    path::{Path, PathBuf},
};

use cullr_core::{FileFormat, ImageId};

use crate::{DeleteMode, DriveInfo, ScannedEntry, platform, scan};

pub(crate) type Failure = (PathBuf, String);

pub(crate) fn execute(
    entries: &[ScannedEntry],
    requested: &[ImageId],
    drive: &DriveInfo,
    mode: DeleteMode,
) -> (Vec<ImageId>, Vec<Failure>) {
    if mode == DeleteMode::RecycleBin && !drive.has_recycle_bin {
        return (
            Vec::new(),
            vec![(
                drive.root.clone(),
                "recycle bin unavailable on this volume".into(),
            )],
        );
    }
    let requested: HashSet<_> = requested.iter().copied().collect();
    let pairs: HashSet<_> = entries
        .iter()
        .filter(|entry| requested.contains(&entry.id) && is_pair_format(entry.file.format))
        .map(|entry| scan::path_key(&entry.file.sidecar_path))
        .collect();
    let mut groups = std::collections::BTreeMap::<String, Vec<&ScannedEntry>>::new();
    let mut survivors = HashSet::new();
    for entry in entries {
        let sidecar = scan::path_key(&entry.file.sidecar_path);
        if requested.contains(&entry.id)
            || (is_pair_format(entry.file.format) && pairs.contains(&sidecar))
        {
            groups.entry(sidecar).or_default().push(entry);
        } else {
            survivors.insert(sidecar);
        }
    }
    let mut removed = Vec::new();
    let mut failed = Vec::new();
    for (key, group) in groups {
        let first = &group[0].file;
        let mut paths: BTreeSet<_> = group.iter().map(|entry| entry.file.path.clone()).collect();
        if !survivors.contains(&key) && first.sidecar_path.is_file() {
            paths.insert(first.sidecar_path.clone());
        }
        let moved = match mode {
            DeleteMode::MoveToRejected => move_group(&first.path, &paths),
            DeleteMode::RecycleBin => trash::delete_all(paths).map_err(|error| error.to_string()),
        };
        match moved {
            Ok(()) => removed.extend(group.iter().map(|entry| entry.id)),
            Err(error) => {
                for entry in group {
                    if !entry.file.path.exists() {
                        removed.push(entry.id);
                    } else {
                        failed.push((entry.file.path.clone(), error.clone()));
                    }
                }
            }
        }
    }
    (removed, failed)
}

fn is_pair_format(format: FileFormat) -> bool {
    format.is_raw() || format == FileFormat::Jpeg
}

fn move_group(primary: &Path, paths: &BTreeSet<PathBuf>) -> Result<(), String> {
    let directory = primary
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("_Rejected");
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let stem = primary.file_stem().unwrap_or_default().to_string_lossy();
    let existing: HashSet<_> = fs::read_dir(&directory)
        .map_err(|error| error.to_string())?
        .filter_map(Result::ok)
        .map(|entry| scan::path_key(&entry.path()))
        .collect();
    let mut index = 0;
    let routes = loop {
        let base = if index == 0 {
            stem.to_string()
        } else {
            format!("{stem} ({index})")
        };
        let routes: Vec<_> = paths
            .iter()
            .map(|from| {
                let to = if let Some(extension) = from.extension() {
                    let mut name = std::ffi::OsString::from(&base);
                    name.push(".");
                    name.push(extension);
                    directory.join(name)
                } else {
                    directory.join(&base)
                };
                (from, to)
            })
            .collect();
        if routes
            .iter()
            .all(|(_, to)| !existing.contains(&scan::path_key(to)))
        {
            break routes;
        }
        index += 1;
    };
    let mut completed = Vec::<(&Path, &Path)>::new();
    for (from, to) in &routes {
        if let Err(error) = platform::move_without_replacing(from, to) {
            let mut message = error.to_string();
            for (source, target) in completed.into_iter().rev() {
                if let Err(rollback) = platform::move_without_replacing(target, source) {
                    message.push_str(&format!(
                        "; rollback for {} failed: {rollback}",
                        source.display()
                    ));
                }
            }
            return Err(message);
        }
        completed.push((from, to));
    }
    Ok(())
}

pub(crate) fn disconnected(error: &io::Error, drive: &DriveInfo) -> bool {
    matches!(error.raw_os_error(), Some(21 | 55 | 64 | 1167))
        || (matches!(error.kind(), io::ErrorKind::NotFound) && !drive.root.exists())
}
