//! Serialized, coalescing XMP writes with completion and echo tracking.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::PathBuf,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, bounded, unbounded};
use cullr_core::SessionId;
use cullr_xmp::{Error, XmpPatch, apply_patch};

use crate::{Event, Notifier, ShutdownReport, scan::path_key, watcher::RecentWrites};

pub(crate) struct Write {
    pub(crate) session: SessionId,
    pub(crate) root: PathBuf,
    pub(crate) sidecar: PathBuf,
    pub(crate) patch: XmpPatch,
}

enum Message {
    Write(Write),
    Flush(Sender<bool>),
    Stop(Instant, Sender<ShutdownReport>),
}

pub(crate) struct Writer {
    sender: Sender<Message>,
    thread: JoinHandle<()>,
}

pub(crate) fn start(
    toolkit: String,
    recent: RecentWrites,
    events: Sender<Event>,
    notify: Notifier,
) -> std::io::Result<Writer> {
    let (sender, receiver) = unbounded();
    let thread = thread::Builder::new()
        .name("cullr-xmp-writer".into())
        .spawn(move || run(&receiver, &toolkit, &recent, &events, &notify))?;
    Ok(Writer { sender, thread })
}

impl Writer {
    pub(crate) fn write(&self, write: Write) {
        let _ = self.sender.send(Message::Write(write));
    }

    pub(crate) fn flush(&self, timeout: Duration) -> bool {
        let (reply, waiting) = bounded(1);
        self.sender.send(Message::Flush(reply)).is_ok()
            && waiting.recv_timeout(timeout).unwrap_or(false)
    }

    pub(crate) fn stop(self, deadline: Instant) -> ShutdownReport {
        let (sender, result) = bounded(1);
        let _ = self.sender.send(Message::Stop(deadline, sender));
        let report = result.recv().unwrap_or_default();
        let _ = self.thread.join();
        report
    }
}

struct Pending {
    write: Write,
    earliest: Instant,
    retried: bool,
}

#[derive(Default)]
struct Queue {
    pending: HashMap<String, Pending>,
    order: VecDeque<String>,
    blocked: HashSet<SessionId>,
    failed: HashSet<PathBuf>,
    published: HashSet<SessionId>,
    barriers: Vec<Sender<bool>>,
    stop: Option<(Instant, Sender<ShutdownReport>)>,
}

fn run(
    channel: &Receiver<Message>,
    toolkit: &str,
    recent: &RecentWrites,
    events: &Sender<Event>,
    notify: &Notifier,
) {
    let mut queue = Queue::default();
    loop {
        for message in channel.try_iter() {
            queue.accept(message);
        }
        queue.publish(events, notify);
        if queue.pending.is_empty() {
            for barrier in queue.barriers.drain(..) {
                let _ = barrier.send(queue.failed.is_empty());
            }
        }
        if queue
            .stop
            .as_ref()
            .is_some_and(|(deadline, _)| queue.pending.is_empty() || Instant::now() >= *deadline)
        {
            if let Some((_, reply)) = queue.stop.take() {
                queue.failed.extend(
                    queue
                        .pending
                        .into_values()
                        .map(|pending| pending.write.sidecar),
                );
                let mut unwritten: Vec<_> = queue.failed.into_iter().collect();
                unwritten.sort_unstable();
                let _ = reply.send(ShutdownReport { unwritten });
            }
            return;
        }
        if !queue.process(toolkit, recent, events, notify) {
            match channel.recv_timeout(Duration::from_millis(100)) {
                Ok(message) => queue.accept(message),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}

impl Queue {
    fn accept(&mut self, message: Message) {
        match message {
            Message::Flush(reply) => self.barriers.push(reply),
            Message::Stop(deadline, reply) => self.stop = Some((deadline, reply)),
            Message::Write(write) => {
                if self.blocked.contains(&write.session) {
                    self.failed.insert(write.sidecar);
                    return;
                }
                let key = path_key(&write.sidecar);
                if let Some(previous) = self.pending.remove(&key) {
                    let Write {
                        session,
                        root,
                        sidecar,
                        patch,
                    } = write;
                    self.pending.insert(
                        key,
                        Pending {
                            write: Write {
                                session,
                                root,
                                sidecar,
                                patch: previous.write.patch.merge(patch),
                            },
                            earliest: previous.earliest,
                            retried: previous.retried,
                        },
                    );
                } else {
                    self.order.push_back(key.clone());
                    self.pending.insert(
                        key,
                        Pending {
                            write,
                            earliest: Instant::now(),
                            retried: false,
                        },
                    );
                }
            }
        }
    }

    fn publish(&mut self, events: &Sender<Event>, notify: &Notifier) {
        let pending: HashSet<_> = self
            .pending
            .values()
            .map(|pending| pending.write.session)
            .collect();
        let sessions: Vec<_> = self
            .published
            .symmetric_difference(&pending)
            .copied()
            .collect();
        for session in &sessions {
            let count = self
                .pending
                .values()
                .filter(|write| write.write.session == *session)
                .count();
            let _ = events.send(Event::XmpStatus {
                session: *session,
                pending: count,
            });
        }
        if !sessions.is_empty() {
            notify();
        }
        self.published = pending;
    }

    fn process(
        &mut self,
        toolkit: &str,
        recent: &RecentWrites,
        events: &Sender<Event>,
        notify: &Notifier,
    ) -> bool {
        for _ in 0..self.order.len() {
            let Some(key) = self.order.pop_front() else {
                break;
            };
            let Some(mut task) = self.pending.remove(&key) else {
                continue;
            };
            let write = &task.write;
            if self.blocked.contains(&write.session) {
                self.failed.insert(write.sidecar.clone());
                continue;
            }
            if task.earliest > Instant::now() || !write.root.exists() {
                self.order.push_back(key.clone());
                self.pending.insert(key, task);
                continue;
            }
            match apply_patch(&write.sidecar, &write.patch, toolkit) {
                Ok(outcome) => {
                    if let Some(hash) = outcome.hash {
                        recent.record(&write.sidecar, hash);
                    }
                    self.failed.remove(&write.sidecar);
                }
                Err(error) => {
                    let read_only = matches!(error, Error::ReadOnly { .. });
                    if !read_only && !task.retried {
                        task.retried = true;
                        task.earliest = Instant::now() + Duration::from_millis(250);
                        self.order.push_back(key.clone());
                        self.pending.insert(key, task);
                    } else {
                        tracing::warn!(%error, path = %write.sidecar.display(), "sidecar write failed");
                        self.failed.insert(write.sidecar.clone());
                        if read_only {
                            self.blocked.insert(write.session);
                        }
                        let _ = events.send(Event::XmpWriteFailed {
                            session: write.session,
                            sidecar: write.sidecar.clone(),
                            read_only,
                        });
                        notify();
                    }
                }
            }
            return true;
        }
        false
    }
}
