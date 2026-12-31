//! In-memory priority queues with deduplication and promotion.

use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use cullr_core::{ImageId, Product, SessionId};

use crate::ScannedEntry;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Lane {
    Interactive,
    Prefetch,
    VisibleThumb,
    VisibleMeta,
    Overscan,
    Background,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Kind {
    Pixels(Product),
    Develop(u32),
    Metadata,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct Key {
    pub(crate) session: SessionId,
    pub(crate) id: ImageId,
    pub(crate) kind: Kind,
}

#[derive(Clone)]
pub(crate) struct Job {
    pub(crate) key: Key,
    pub(crate) entry: ScannedEntry,
    pub(crate) lane: Lane,
    pub(crate) epoch: Option<(Arc<AtomicU64>, u64)>,
}

impl Job {
    pub(crate) fn cancelled(&self) -> bool {
        self.epoch
            .as_ref()
            .is_some_and(|(epoch, captured)| epoch.load(Ordering::Relaxed) != *captured)
    }
}

#[derive(Default)]
pub(crate) struct Scheduler {
    lanes: [VecDeque<Key>; 6],
    queued: HashMap<Key, Job>,
    inflight: HashMap<Key, Lane>,
}

impl Scheduler {
    pub(crate) fn push(&mut self, job: Job) {
        if let Some(lane) = self.inflight.get_mut(&job.key) {
            // A background thumbnail already decoding can serve a later visible request.
            *lane = (*lane).min(job.lane);
            return;
        }
        match self.queued.get(&job.key) {
            Some(old) if old.lane <= job.lane && !old.cancelled() => return,
            _ => {}
        }
        self.lanes[job.lane as usize].push_back(job.key);
        self.queued.insert(job.key, job);
    }

    pub(crate) fn pop(&mut self) -> Option<Job> {
        for (index, lane) in self.lanes.iter_mut().enumerate() {
            while let Some(key) = lane.pop_front() {
                if self
                    .queued
                    .get(&key)
                    .is_some_and(|job| job.lane as usize == index)
                {
                    let job = self.queued.remove(&key)?;
                    if !job.cancelled() {
                        self.inflight.insert(key, job.lane);
                        return Some(job);
                    }
                }
            }
        }
        None
    }

    pub(crate) fn depths(&self) -> [usize; 6] {
        let mut depths = [0; 6];
        for job in self.queued.values().filter(|job| !job.cancelled()) {
            depths[job.lane as usize] += 1;
        }
        depths
    }

    pub(crate) fn finish(&mut self, job: &Job) -> Lane {
        self.inflight.remove(&job.key).unwrap_or(job.lane)
    }

    pub(crate) fn cancel_session(&mut self) {
        self.queued.clear();
        for lane in &mut self.lanes {
            lane.clear();
        }
    }

    pub(crate) fn demote_thumbnails(&mut self) {
        // Survey tiles expire with their page instead of becoming background warmup.
        for (key, job) in &mut self.queued {
            if matches!(job.key.kind, Kind::Pixels(Product::Thumb(_)))
                && job.lane != Lane::Background
                && job.epoch.is_none()
            {
                job.lane = Lane::Background;
                self.lanes[Lane::Background as usize].push_back(*key);
            }
        }
    }

    pub(crate) fn remove(&mut self, session: SessionId, id: ImageId) {
        self.queued
            .retain(|key, _| key.session != session || key.id != id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cullr_core::{FileFormat, NewEntry, ThumbBucket};

    fn job(id: u32, lane: Lane) -> Job {
        let id = ImageId(id);
        Job {
            key: Key {
                session: SessionId(1),
                id,
                kind: Kind::Metadata,
            },
            entry: ScannedEntry {
                id,
                file: NewEntry {
                    path: "test.jpg".into(),
                    format: FileFormat::Jpeg,
                    size: 42,
                    modified: std::time::SystemTime::UNIX_EPOCH,
                    sidecar_path: "test.xmp".into(),
                },
            },
            lane,
            epoch: None,
        }
    }

    #[test]
    fn prioritizes_promotions_and_deduplicates_running_work() {
        let mut scheduler = Scheduler::default();
        scheduler.push(job(0, Lane::Background));
        scheduler.push(job(1, Lane::Background));
        scheduler.push(job(1, Lane::VisibleMeta));
        let working = scheduler.pop().unwrap();
        assert_eq!(working.key.id, ImageId(1));
        assert_eq!(working.lane, Lane::VisibleMeta);
        scheduler.push(job(1, Lane::Interactive));
        assert_eq!(scheduler.pop().unwrap().key.id, ImageId(0));
        assert!(scheduler.pop().is_none());
    }

    #[test]
    fn running_cache_warmup_completes_as_a_visible_thumbnail() {
        let mut scheduler = Scheduler::default();
        let mut request = job(0, Lane::Background);
        request.key.kind = Kind::Pixels(Product::Thumb(ThumbBucket::M512));
        scheduler.push(request.clone());
        let working = scheduler.pop().unwrap();
        assert_eq!(working.lane, Lane::Background);

        request.lane = Lane::VisibleThumb;
        scheduler.push(request.clone());
        request.lane = Lane::Overscan;
        scheduler.push(request);
        assert!(scheduler.pop().is_none());
        assert_eq!(scheduler.finish(&working), Lane::VisibleThumb);
    }

    #[test]
    fn expired_survey_thumbnails_do_not_move_to_the_background() {
        let mut scheduler = Scheduler::default();
        let epoch = Arc::new(AtomicU64::new(0));
        let mut old = job(0, Lane::VisibleThumb);
        old.key.kind = Kind::Pixels(Product::Thumb(ThumbBucket::L1024));
        old.epoch = Some((epoch.clone(), 0));
        scheduler.push(old);
        epoch.store(1, Ordering::Relaxed);
        scheduler.demote_thumbnails();
        assert!(scheduler.pop().is_none());
    }

    #[test]
    fn drops_old_navigation_epochs() {
        let mut scheduler = Scheduler::default();
        let epoch = Arc::new(AtomicU64::new(0));
        let mut old = job(1, Lane::Prefetch);
        old.epoch = Some((epoch.clone(), 0));
        scheduler.push(old);
        epoch.store(1, Ordering::Relaxed);
        assert!(scheduler.pop().is_none());
    }
}
