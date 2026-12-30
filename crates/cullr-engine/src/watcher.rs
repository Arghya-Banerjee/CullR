//! Debounced filesystem notifications and suppression of own sidecar writes.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use crossbeam_channel::{Receiver, unbounded};
use notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{DebounceEventResult, Debouncer, RecommendedCache, new_debouncer};
use parking_lot::Mutex;
use xxhash_rust::xxh3::xxh3_64;

use crate::scan::path_key;

pub(crate) type Watcher = Debouncer<RecommendedWatcher, RecommendedCache>;

pub(crate) fn start(
    root: &Path,
    recursive: bool,
) -> notify::Result<(Watcher, Receiver<DebounceEventResult>)> {
    let (sender, receiver) = unbounded();
    let mut watcher = new_debouncer(Duration::from_millis(200), None, move |events| {
        let _ = sender.send(events);
    })?;
    let mode = if recursive {
        RecursiveMode::Recursive
    } else {
        RecursiveMode::NonRecursive
    };
    watcher.watch(root, mode)?;
    Ok((watcher, receiver))
}

#[derive(Clone, Default)]
pub(crate) struct RecentWrites(Arc<Mutex<HashMap<String, (u64, Instant)>>>);

impl RecentWrites {
    pub(crate) fn record(&self, path: &Path, hash: u64) {
        let mut writes = self.0.lock();
        writes.retain(|_, (_, at)| at.elapsed() < Duration::from_secs(5));
        writes.insert(path_key(path), (hash, Instant::now()));
    }

    pub(crate) fn own(&self, path: &Path, bytes: &[u8]) -> bool {
        let hash = xxh3_64(bytes);
        let mut writes = self.0.lock();
        writes.retain(|_, (_, at)| at.elapsed() < Duration::from_secs(5));
        writes
            .get(&path_key(path))
            .is_some_and(|&(expected, _)| expected == hash)
    }
}

pub(crate) fn ignored(path: &Path) -> bool {
    path.extension().is_some_and(|value| value == "tmp")
        || path.ancestors().any(|path| {
            path.file_name()
                .is_some_and(|value| value.eq_ignore_ascii_case(std::ffi::OsStr::new("_Rejected")))
        })
}

pub(crate) fn sidecar(path: &Path) -> bool {
    path.extension()
        .is_some_and(|value| value.eq_ignore_ascii_case(std::ffi::OsStr::new("xmp")))
}

pub(crate) fn rename(event: &notify::Event) -> Option<(PathBuf, PathBuf)> {
    use notify::{
        EventKind,
        event::{ModifyKind, RenameMode},
    };
    if matches!(
        event.kind,
        EventKind::Modify(ModifyKind::Name(RenameMode::Both))
    ) && let [old, new] = event.paths.as_slice()
    {
        return Some((old.clone(), new.clone()));
    }
    None
}
