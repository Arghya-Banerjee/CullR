//! Engine-side folder session and diff reconciliation.

use std::{
    collections::{HashMap, HashSet},
    io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use crossbeam_channel::Receiver;
use cullr_core::{ImageId, NewEntry, SessionId};
use notify_debouncer_full::DebounceEventResult;

use crate::{
    DriveInfo, DriveKind, Event, ScannedEntry,
    iogate::IoGate,
    platform, scan,
    watcher::{self, RecentWrites, Watcher},
};

pub(crate) struct Session {
    pub(crate) id: SessionId,
    pub(crate) root: PathBuf,
    pub(crate) drive: DriveInfo,
    pub(crate) read_only: bool,
    pub(crate) offline: bool,
    pub(crate) nav: Arc<AtomicU64>,
    pub(crate) gate: Arc<IoGate>,
    pub(crate) entries: Vec<Option<ScannedEntry>>,
    recursive: bool,
    watch: Option<(Watcher, Receiver<DebounceEventResult>)>,
}

impl Session {
    pub(crate) fn open(id: SessionId, root: PathBuf, recursive: bool, workers: usize) -> Self {
        let drive = platform::volume(&root);
        let permits = match drive.kind {
            DriveKind::FixedHdd => 1,
            DriveKind::Removable | DriveKind::Network => 2,
            DriveKind::FixedSsd | DriveKind::Unknown => workers,
        };
        // On Windows the directory attribute is used for Explorer customization.
        // The writer reports actual access denials when it creates a sidecar.
        let read_only = drive.read_only
            || cfg!(not(windows))
                && std::fs::metadata(&root).is_ok_and(|meta| meta.permissions().readonly());
        let watch = start_watcher(&root, recursive);
        Self {
            id,
            root,
            drive,
            read_only,
            offline: false,
            nav: Arc::new(AtomicU64::new(0)),
            gate: Arc::new(IoGate::new(permits)),
            entries: Vec::new(),
            recursive,
            watch,
        }
    }

    pub(crate) fn scan_initial(&mut self, mut send: impl FnMut(Event)) -> io::Result<()> {
        let started = Instant::now();
        let root = self.root.clone();
        let mut batch = Vec::new();
        let mut last_batch = Instant::now();
        let mut total = 0;
        let result = scan::scan(&root, self.recursive, |entry| {
            if let Some(entry) = self.insert(entry) {
                total += 1;
                batch.push(entry);
                if batch.len() >= 256 || last_batch.elapsed() >= Duration::from_millis(16) {
                    send(Event::ScanBatch {
                        session: self.id,
                        entries: std::mem::take(&mut batch),
                    });
                    last_batch = Instant::now();
                }
            }
        });
        if !batch.is_empty() {
            send(Event::ScanBatch {
                session: self.id,
                entries: batch,
            });
        }
        send(Event::ScanFinished {
            session: self.id,
            total,
            elapsed: started.elapsed(),
        });
        result
    }

    pub(crate) fn insert(&mut self, file: NewEntry) -> Option<ScannedEntry> {
        let id = ImageId(u32::try_from(self.entries.len()).ok()?);
        let entry = ScannedEntry { id, file };
        self.entries.push(Some(entry.clone()));
        Some(entry)
    }

    pub(crate) fn lookup(&self, id: ImageId) -> Option<&ScannedEntry> {
        self.entries.get(id.index())?.as_ref()
    }

    pub(crate) fn reconnect(&mut self) {
        self.offline = false;
        self.watch = start_watcher(&self.root, self.recursive);
    }

    pub(crate) fn cancel(&self) {
        self.nav.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn notices(&self) -> Option<Notices> {
        let (_, receiver) = self.watch.as_ref()?;
        let mut question = Notices::default();
        for result in receiver.try_iter() {
            match result {
                Ok(events) => {
                    for event in events {
                        if let Some((old, new)) = watcher::rename(&event)
                            && !watcher::ignored(&old)
                            && !watcher::ignored(&new)
                        {
                            question.renames.push((old, new));
                        }
                        for path in &event.paths {
                            if watcher::ignored(path) {
                                continue;
                            }
                            if watcher::sidecar(path) {
                                question.xmp.insert(path.clone());
                            } else {
                                question.rescan = true;
                                question.touched.insert(scan::path_key(path));
                            }
                        }
                    }
                }
                Err(errors) => {
                    tracing::warn!(?errors, root = %self.root.display(), "folder watcher requested a rescan");
                    question.rescan = true;
                }
            }
        }
        (question.rescan || !question.xmp.is_empty()).then_some(question)
    }

    pub(crate) fn reconcile(
        &mut self,
        notices: Notices,
        recent: &RecentWrites,
    ) -> io::Result<(Event, Vec<ImageId>)> {
        let mut added = Vec::new();
        let mut removed = Vec::new();
        let mut renamed = Vec::new();
        let mut modified_images = Vec::new();
        let mut invalidated = Vec::new();
        if notices.rescan {
            let mut files = HashMap::new();
            scan::scan(&self.root, self.recursive, |file| {
                files.insert(scan::path_key(&file.path), file);
            })?;
            let pairs: HashMap<_, _> = notices
                .renames
                .into_iter()
                .map(|(old, new)| (scan::path_key(&old), scan::path_key(&new)))
                .collect();
            for slot in &mut self.entries {
                let Some(entry) = slot else { continue };
                let old_key = scan::path_key(&entry.file.path);
                let current = files.remove(&old_key).or_else(|| {
                    pairs
                        .get(&old_key)
                        .and_then(|new_key| files.remove(new_key))
                });
                if let Some(current) = current {
                    if current.path != entry.file.path {
                        renamed.push((entry.file.path.clone(), current.path.clone()));
                    }
                    if current.size != entry.file.size
                        || current.modified != entry.file.modified
                        || notices.touched.contains(&old_key)
                    {
                        modified_images.push(current.path.clone());
                        invalidated.push(entry.id);
                    }
                    entry.file = current;
                } else {
                    invalidated.push(entry.id);
                    removed.push(entry.file.path.clone());
                    *slot = None;
                }
            }
            let mut remaining: Vec<_> = files.into_values().collect();
            remaining.sort_unstable_by(|left, right| left.path.cmp(&right.path));
            for file in remaining {
                if let Some(entry) = self.insert(file) {
                    added.push(entry);
                }
            }
        }
        let mut sidecars_changed = Vec::new();
        for path in notices.xmp {
            let bytes = match std::fs::read(&path) {
                Ok(bytes) => bytes,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    sidecars_changed.push((path, None));
                    continue;
                }
                Err(error) => {
                    tracing::debug!(%error, path = %path.display(), "sidecar watcher read failed");
                    continue;
                }
            };
            if !recent.own(&path, &bytes) {
                match cullr_xmp::parse_xmp(&bytes) {
                    Ok(data) => sidecars_changed.push((path, Some(data))),
                    Err(error) => {
                        tracing::warn!(%error, path = %path.display(), "invalid external sidecar");
                    }
                }
            }
        }
        Ok((
            Event::FsChanges {
                session: self.id,
                added,
                removed,
                renamed,
                modified_images,
                sidecars_changed,
            },
            invalidated,
        ))
    }
}

fn start_watcher(root: &Path, recursive: bool) -> Option<(Watcher, Receiver<DebounceEventResult>)> {
    match watcher::start(root, recursive) {
        Ok(watcher) => Some(watcher),
        Err(error) => {
            tracing::warn!(%error, root = %root.display(), "folder watching is unavailable");
            None
        }
    }
}

#[derive(Default)]
pub(crate) struct Notices {
    pub(crate) rescan: bool,
    touched: HashSet<String>,
    renames: Vec<(PathBuf, PathBuf)>,
    xmp: HashSet<PathBuf>,
}

impl Notices {
    pub(crate) fn rescan() -> Self {
        Self {
            rescan: true,
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_initial_scan_finishes_indexing() {
        let temp = tempfile::tempdir().unwrap();
        let id = SessionId(1);
        let mut session = Session::open(id, temp.path().join("missing"), false, 1);
        let mut events = Vec::new();

        let error = session
            .scan_initial(|event| events.push(event))
            .unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert!(matches!(
            events.as_slice(),
            [Event::ScanFinished {
                session,
                total: 0,
                ..
            }] if *session == id
        ));
    }

    #[cfg(windows)]
    #[test]
    fn folder_readonly_attribute_does_not_block_sidecars() {
        let temp = tempfile::tempdir().unwrap();
        let original = std::fs::metadata(temp.path()).unwrap().permissions();
        let mut attributes = original.clone();
        attributes.set_readonly(true);
        std::fs::set_permissions(temp.path(), attributes).unwrap();

        let session = Session::open(SessionId(1), temp.path().to_owned(), false, 1);
        std::fs::set_permissions(temp.path(), original).unwrap();

        assert!(!session.read_only);
    }
}
