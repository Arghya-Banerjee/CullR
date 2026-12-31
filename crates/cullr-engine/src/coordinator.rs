//! Coordinator ownership, request dispatch and result batching.

use std::{
    collections::HashSet,
    path::PathBuf,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

use crossbeam_channel::{Receiver, Sender, select, tick, unbounded};
use cullr_core::{ImageId, Product, SessionId, ThumbBucket};
use cullr_decode::DecodeError;

use crate::{
    Command, EngineConfig, Event, MetadataItem, Notifier, Request, ShutdownReport,
    cache::{Cache, Pixels},
    delete, diskcache,
    jobs::{self, Finished, Outcome, Work},
    platform,
    scheduler::{Job, Key, Kind, Lane, Scheduler},
    session::{Notices, Session},
    watcher::RecentWrites,
    xmp_writer::{self, Writer},
};

mod changes;

#[derive(Clone)]
struct Navigation {
    active: ImageId,
    neighbors: Vec<ImageId>,
    edge: u32,
    full: bool,
    candidate: Option<ImageId>,
    epoch: u64,
}

#[derive(Clone)]
struct SurveyThumbs {
    photos: Vec<ImageId>,
    focused: Option<ImageId>,
    bucket: ThumbBucket,
}

struct State {
    config: EngineConfig,
    notify: Notifier,
    events: Sender<Event>,
    cache: Cache,
    recent: RecentWrites,
    write: Option<Writer>,
    session: Option<Session>,
    next_session: u64,
    scheduler: Scheduler,
    worker_count: usize,
    busy: usize,
    work: Sender<Work>,
    navigation: Option<Navigation>,
    visible: Option<(Vec<ImageId>, Vec<ImageId>, ThumbBucket)>,
    survey: Option<SurveyThumbs>,
    meta: Vec<MetadataItem>,
    metadata_loaded: HashSet<ImageId>,
    last_poll: Instant,
}

pub(crate) fn run(
    config: EngineConfig,
    notify: Notifier,
    events: Sender<Event>,
    requests: &Receiver<Request>,
) {
    let recent = RecentWrites::default();
    let write = xmp_writer::start(
        config.toolkit.clone(),
        recent.clone(),
        events.clone(),
        notify.clone(),
    )
    .ok();
    let (work, worker_requests) = unbounded();
    let (worker_output, results) = unbounded();
    let disk = config.disk_cache.clone().and_then(diskcache::start);
    let requested_workers = config
        .workers
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map_or(2, |count| count.get().saturating_sub(1))
                .clamp(2, 12)
        })
        .clamp(1, 12);
    let mut workers = Vec::new();
    for index in 0..requested_workers {
        let client = disk.as_ref().map(|(client, _)| client.clone());
        match jobs::spawn(
            index + 1,
            worker_requests.clone(),
            worker_output.clone(),
            client,
        ) {
            Ok(worker) => workers.push(worker),
            Err(error) => tracing::warn!(%error, "could not start a decode worker"),
        }
    }
    drop(worker_requests);
    drop(worker_output);
    let mut state = State {
        cache: Cache::new(config.ram_budget_bytes),
        config,
        notify,
        events,
        recent,
        write,
        work,
        session: None,
        next_session: 0,
        scheduler: Scheduler::default(),
        worker_count: workers.len(),
        busy: 0,
        navigation: None,
        visible: None,
        survey: None,
        meta: Vec::new(),
        last_poll: Instant::now(),
        metadata_loaded: HashSet::new(),
    };
    let timer = tick(Duration::from_millis(16));
    let reply = loop {
        select! {
            recv(requests) -> received => match received {
                Ok(Request::Command(command)) => state.command(command),
                Ok(Request::Shutdown(deadline, reply)) => break Some((deadline, reply)),
                Err(_) => break None,
            },
            recv(results) -> received => {
                if let Ok(result) = received {
                    state.result(result);
                } else if state.worker_count != 0 {
                    state.worker_count = 0;
                    state.error("all decode workers stopped".into());
                } else {
                    // A disconnected input would otherwise remain immediately ready.
                    match requests.recv() {
                        Ok(Request::Command(command)) => state.command(command),
                        Ok(Request::Shutdown(deadline, reply)) => break Some((deadline, reply)),
                        Err(_) => break None,
                    }
                }
            },
            recv(timer) -> _ => state.tick(),
        }
        state.dispatch();
    };
    state.close();
    let deadline = reply.as_ref().map_or_else(
        || Instant::now() + Duration::from_secs(3),
        |(deadline, _)| *deadline,
    );
    let report = state
        .write
        .take()
        .map_or_else(ShutdownReport::default, |writer| writer.stop(deadline));
    drop(state.work);
    for worker in workers {
        let _ = worker.join();
    }
    if let Some((client, thread)) = disk {
        drop(client);
        let _ = thread.join();
    }
    if let Some((_, reply)) = reply {
        let _ = reply.send(report);
    }
}

impl State {
    fn send(&self, event: Event) {
        if self.events.send(event).is_ok() {
            (self.notify)();
        }
    }

    fn error(&self, message: String) {
        self.send(Event::Error { message });
    }

    fn command(&mut self, command: Command) {
        match command {
            Command::OpenFolder {
                path,
                include_subfolders,
                group_raw_jpeg: _,
            } => self.open(path, include_subfolders),
            Command::CloseFolder => self.close(),
            Command::Rescan => self.reconcile(Notices::rescan()),
            Command::Navigate {
                session,
                active,
                mut neighbors,
                display_long_edge,
                want_full,
                compare_candidate,
            } => {
                if let Some(folder) = self.session.as_ref().filter(|folder| folder.id == session) {
                    let epoch = folder.nav.fetch_add(1, Ordering::Relaxed) + 1;
                    neighbors.truncate(
                        usize::from(self.config.prefetch_ahead)
                            + usize::from(self.config.prefetch_behind),
                    );
                    self.navigation = Some(Navigation {
                        active,
                        neighbors,
                        edge: display_long_edge.max(1),
                        full: want_full,
                        candidate: compare_candidate,
                        epoch,
                    });
                    self.schedule_navigation();
                }
            }
            Command::VisibleThumbs {
                session,
                visible,
                overscan,
                bucket,
            } => {
                if self
                    .session
                    .as_ref()
                    .is_some_and(|folder| folder.id == session)
                {
                    self.scheduler.demote_thumbnails();
                    self.visible = Some((visible, overscan, bucket));
                    self.schedule_visible();
                }
            }
            Command::SurveyThumbs {
                session,
                photos,
                focused,
                bucket,
            } => {
                if let Some(folder) = self.session.as_ref().filter(|folder| folder.id == session)
                    && (bucket.is_some() || self.survey.is_some())
                {
                    self.navigation = None;
                    folder.nav.fetch_add(1, Ordering::Relaxed);
                    self.survey = bucket.map(|bucket| SurveyThumbs {
                        photos,
                        focused,
                        bucket,
                    });
                    self.scheduler.demote_thumbnails();
                    self.schedule_visible();
                }
            }
            Command::WriteXmp {
                session,
                sidecar,
                patch,
            } => self.queue_write(session, sidecar, patch),
            Command::Delete {
                session,
                items,
                mode,
            } => self.delete(session, &items, mode),
            Command::ListDrives => self.send(Event::Drives {
                drives: platform::list_drives(),
            }),
            Command::ListSubfolders { path } => {
                if let Err(error) = self.work.send(Work::Folders(path))
                    && let Work::Folders(path) = error.0
                {
                    self.error(format!(
                        "could not list {}: folder worker unavailable",
                        path.display()
                    ));
                    self.send(Event::Subfolders {
                        path,
                        children: Vec::new(),
                    });
                }
            }
            Command::SetRamBudget(bytes) => self.cache.set_budget(bytes),
            Command::SetPrefetch { ahead, behind } => {
                self.config.prefetch_ahead = ahead;
                self.config.prefetch_behind = behind;
            }
        }
    }

    fn open(&mut self, root: PathBuf, recursive: bool) {
        let started = Instant::now();
        self.close();
        self.next_session = self.next_session.wrapping_add(1);
        let id = SessionId(self.next_session);
        let mut session = Session::open(id, root.clone(), recursive, self.worker_count);
        self.send(Event::FolderOpened {
            session: id,
            root: root.clone(),
        });
        if session.read_only {
            self.send(Event::FolderReadOnly { session: id, root });
        }
        tracing::debug!(path = %session.root.display(), elapsed = ?started.elapsed(), "folder opened");
        let mut first_batch = true;
        if let Err(error) = session.scan_initial(|event| {
            match &event {
                Event::ScanBatch { .. } if std::mem::take(&mut first_batch) => {
                    tracing::debug!(elapsed = ?started.elapsed(), "first folder scan batch");
                }
                Event::ScanFinished { total, .. } => {
                    tracing::debug!(elapsed = ?started.elapsed(), total, "folder scan finished");
                }
                _ => {}
            }
            self.send(event);
        }) {
            self.error(format!(
                "could not scan {}: {error}",
                session.root.display()
            ));
        }
        let ids: Vec<_> = session
            .entries
            .iter()
            .flatten()
            .map(|entry| entry.id)
            .collect();
        self.session = Some(session);
        for id in ids {
            self.request(id, Kind::Metadata, Lane::Background);
            if self.config.disk_cache.is_some() {
                self.request(
                    id,
                    Kind::Pixels(Product::Thumb(ThumbBucket::M512)),
                    Lane::Background,
                );
            }
        }
    }

    fn close(&mut self) {
        if let Some(session) = self.session.take() {
            session.cancel();
        }
        self.cache.clear();
        self.scheduler.cancel_session();
        self.navigation = None;
        self.visible = None;
        self.survey = None;
        self.meta.clear();
        self.metadata_loaded.clear();
    }

    fn schedule_navigation(&mut self) {
        if let Some(nav) = self.navigation.clone() {
            let display = Kind::Pixels(Product::Display(nav.edge));
            self.request(nav.active, display, Lane::Interactive);
            if nav.full {
                self.request(nav.active, Kind::Pixels(Product::Full), Lane::Interactive);
            }
            if let Some(candidate) = nav.candidate {
                self.request(candidate, display, Lane::Interactive);
                if nav.full {
                    self.request(candidate, Kind::Pixels(Product::Full), Lane::Interactive);
                }
            }
            for id in nav.neighbors {
                self.request(id, display, Lane::Prefetch);
            }
        }
    }

    fn schedule_visible(&mut self) {
        if let Some(SurveyThumbs {
            photos,
            focused,
            bucket,
        }) = self.survey.clone()
        {
            let product = Kind::Pixels(Product::Thumb(bucket));
            for id in photos {
                let lane = if Some(id) == focused {
                    Lane::Interactive
                } else {
                    Lane::VisibleThumb
                };
                self.request(id, product, lane);
                self.request(id, Kind::Metadata, Lane::VisibleMeta);
            }
        }
        if let Some((visible, overscan, bucket)) = self.visible.clone() {
            for id in visible {
                self.request(id, Kind::Pixels(Product::Thumb(bucket)), Lane::VisibleThumb);
                self.request(id, Kind::Metadata, Lane::VisibleMeta);
            }
            for id in overscan {
                self.request(id, Kind::Pixels(Product::Thumb(bucket)), Lane::Overscan);
                self.request(id, Kind::Metadata, Lane::Overscan);
            }
        }
    }

    fn request(&mut self, id: ImageId, kind: Kind, lane: Lane) {
        if kind == Kind::Metadata && self.metadata_loaded.contains(&id) {
            return;
        }
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let Some(entry) = session.lookup(id) else {
            return;
        };
        if let Kind::Pixels(product) = kind
            && let Some(pixels) = self.cache.get((session.id, id, product))
        {
            self.emit_pixels(session.id, id, product, pixels);
            return;
        }
        let survey_tile = self.survey.as_ref().is_some_and(|page| {
            kind == Kind::Pixels(Product::Thumb(page.bucket)) && page.photos.contains(&id)
        });
        let epoch = if survey_tile {
            Some((session.nav.clone(), session.nav.load(Ordering::Relaxed)))
        } else if lane <= Lane::Prefetch {
            self.navigation
                .as_ref()
                .map(|nav| (session.nav.clone(), nav.epoch))
        } else {
            None
        };
        let key = Key {
            session: session.id,
            id,
            kind,
        };
        self.scheduler.push(Job {
            key,
            entry: entry.clone(),
            lane,
            epoch,
        });
    }

    fn dispatch(&mut self) {
        let Some(session) = self.session.as_ref().filter(|session| !session.offline) else {
            return;
        };
        while self.busy < self.worker_count {
            let Some(job) = self.scheduler.pop() else {
                break;
            };
            if self
                .work
                .send(Work::Photo(job, session.gate.clone()))
                .is_err()
            {
                break;
            }
            self.busy += 1;
        }
    }

    fn result(&mut self, result: Finished) {
        let (job, outcome) = match result {
            Finished::Photo(job, outcome) => (job, outcome),
            Finished::Folders(path, children) => {
                let children = children.unwrap_or_else(|error| {
                    self.error(format!("could not list {}: {error}", path.display()));
                    Vec::new()
                });
                self.send(Event::Subfolders { path, children });
                return;
            }
        };
        self.busy = self.busy.saturating_sub(1);
        let key = job.key;
        let lane = self.scheduler.finish(&job);
        let Some(folder) = self
            .session
            .as_ref()
            .filter(|folder| folder.id == key.session)
        else {
            return;
        };
        let valid = folder.lookup(key.id).is_some_and(|current| {
            current.file.modified == job.entry.file.modified
                && current.file.size == job.entry.file.size
                && current.file.path == job.entry.file.path
        });
        if !valid {
            self.schedule_navigation();
            self.schedule_visible();
            return;
        }
        match outcome {
            Outcome::Cancelled => {
                if matches!(key.kind, Kind::Pixels(Product::Thumb(_))) {
                    self.schedule_visible();
                } else {
                    self.schedule_navigation();
                }
            }
            Outcome::Metadata(item) => {
                self.metadata_loaded.insert(item.0);
                self.meta.push(*item);
                if self.meta.len() >= 256 {
                    self.flush_meta();
                }
            }
            Outcome::Pixels(product, pixels) => {
                if lane == Lane::Background && matches!(product, Product::Thumb(_)) {
                    return;
                }
                let provisional = !pixels.image.is_final();
                self.cache
                    .put((key.session, key.id, product), pixels.clone());
                self.emit_pixels(key.session, key.id, product, pixels);
                if let Product::Display(edge) = product
                    && provisional
                    && self.navigation.as_ref().is_some_and(|nav| {
                        (nav.active == key.id || nav.candidate == Some(key.id)) && nav.edge == edge
                    })
                {
                    self.request(key.id, Kind::Develop(edge), Lane::Prefetch);
                }
            }
            Outcome::Error(error) => {
                if let DecodeError::Io(source) = &error
                    && delete::disconnected(source, &folder.drive)
                {
                    self.offline();
                    return;
                }
                if !matches!(key.kind, Kind::Develop(_)) {
                    self.send(Event::DecodeFailed {
                        session: key.session,
                        id: key.id,
                        reason: error.to_string(),
                        codec_missing: matches!(error, DecodeError::CodecMissing(_)),
                    });
                }
            }
        }
    }

    fn emit_pixels(&self, session: SessionId, id: ImageId, product: Product, pixels: Pixels) {
        match product {
            Product::Thumb(bucket) => self.send(Event::Thumb {
                session,
                id,
                bucket,
                image: pixels.image,
            }),
            Product::Display(_) => {
                if let Some(histogram) = pixels.histogram {
                    self.send(Event::Display {
                        session,
                        id,
                        is_final: pixels.image.is_final(),
                        image: pixels.image,
                        histogram,
                    });
                }
            }
            Product::Full => self.send(Event::Full {
                session,
                id,
                image: pixels.image,
            }),
        }
    }

    fn flush_meta(&mut self) {
        if !self.meta.is_empty()
            && let Some(session) = self.session.as_ref().map(|folder| folder.id)
        {
            let items = std::mem::take(&mut self.meta);
            self.send(Event::MetadataBatch { session, items });
        }
    }
}
