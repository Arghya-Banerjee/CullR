//! Watch reconciliation, drive transitions, and side effects.

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use cullr_core::SessionId;
use cullr_xmp::XmpPatch;

use crate::{
    DeleteMode, Event, delete, scan,
    scheduler::{Kind, Lane},
    session::Notices,
    xmp_writer::Write,
};

use super::State;

impl State {
    pub(super) fn tick(&mut self) {
        self.flush_meta();
        if let Some(notices) = self
            .session
            .as_ref()
            .filter(|folder| !folder.offline)
            .and_then(crate::session::Session::notices)
        {
            self.reconcile(notices);
        }
        if self.last_poll.elapsed() >= Duration::from_secs(1) {
            self.last_poll = Instant::now();
            self.drive_poll();
            let mut stats = self.cache.stats();
            stats.queued = self.scheduler.depths();
            self.send(Event::Stats { stats });
        }
    }

    pub(super) fn reconcile(&mut self, notices: Notices) {
        let Some(folder) = self.session.as_mut() else {
            return;
        };
        let (event, invalidated) = match folder.reconcile(notices, &self.recent) {
            Ok(result) => result,
            Err(error) => {
                if delete::disconnected(&error, &folder.drive) {
                    self.offline();
                } else {
                    self.error(format!("folder rescan failed: {error}"));
                }
                return;
            }
        };
        let session = folder.id;
        let new_ids = match &event {
            Event::FsChanges { added, .. } => {
                added.iter().map(|entry| entry.id).collect::<Vec<_>>()
            }
            _ => Vec::new(),
        };
        for &id in &invalidated {
            self.cache.purge(session, id);
            self.metadata_loaded.remove(&id);
            self.scheduler.remove(session, id);
        }
        self.send(event);
        for id in new_ids.into_iter().chain(invalidated) {
            self.request(id, Kind::Metadata, Lane::Background);
        }
        self.schedule_navigation();
        self.schedule_visible();
    }

    pub(super) fn queue_write(&self, session: SessionId, sidecar: PathBuf, patch: XmpPatch) {
        let Some(folder) = self.session.as_ref().filter(|folder| folder.id == session) else {
            return;
        };
        if folder.read_only {
            return;
        }
        let key = scan::path_key(&sidecar);
        if !folder
            .entries
            .iter()
            .flatten()
            .any(|entry| scan::path_key(&entry.file.sidecar_path) == key)
        {
            self.send(Event::XmpWriteFailed {
                session,
                sidecar,
                read_only: false,
            });
            return;
        }
        if let Some(writer) = &self.write {
            writer.write(Write {
                session,
                root: folder.drive.root.clone(),
                sidecar,
                patch,
            });
        } else {
            self.send(Event::XmpWriteFailed {
                session,
                sidecar,
                read_only: false,
            });
        }
    }

    pub(super) fn delete(
        &mut self,
        session: SessionId,
        ids: &[cullr_core::ImageId],
        mode: DeleteMode,
    ) {
        let Some(folder) = self.session.as_mut().filter(|folder| folder.id == session) else {
            return;
        };
        if self
            .write
            .as_ref()
            .is_some_and(|writer| !writer.flush(Duration::from_secs(3)))
        {
            self.error("could not flush pending sidecar writes before moving photos".into());
            return;
        }
        let entries: Vec<_> = folder.entries.iter().flatten().cloned().collect();
        let (removed, failed) = delete::execute(&entries, ids, &folder.drive, mode);
        for id in &removed {
            folder.entries[id.index()] = None;
            self.scheduler.remove(session, *id);
            self.cache.purge(session, *id);
        }
        self.send(Event::DeleteFinished {
            session,
            removed,
            failed,
        });
    }

    pub(super) fn offline(&mut self) {
        let Some(folder) = self.session.as_mut().filter(|folder| !folder.offline) else {
            return;
        };
        folder.offline = true;
        let event = Event::DriveDisconnected {
            session: folder.id,
            root: folder.drive.root.clone(),
        };
        self.send(event);
    }

    fn drive_poll(&mut self) {
        let Some(folder) = &mut self.session else {
            return;
        };
        let available = drive_available(&folder.drive.root);
        if available && folder.offline {
            folder.reconnect();
            let event = Event::DriveReconnected {
                session: folder.id,
                root: folder.drive.root.clone(),
            };
            self.send(event);
            self.reconcile(Notices::rescan());
        } else if !available {
            self.offline();
        }
    }
}

fn drive_available(root: &Path) -> bool {
    root.is_dir()
}
