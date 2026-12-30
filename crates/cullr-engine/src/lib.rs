//! Background scheduling, caches and filesystem operations for Cullr.
//!
//! Commands enqueue without waiting for a disk, decoder or UI.

use std::{
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use crossbeam_channel::{Receiver, Sender, bounded, unbounded};

mod api;
mod cache;
mod coordinator;
mod delete;
mod diskcache;
mod iogate;
mod jobs;
mod platform;
mod scan;
mod scheduler;
mod session;
mod watcher;
mod xmp_writer;

pub use api::{
    Command, DeleteMode, DriveInfo, DriveKind, EngineConfig, Event, FolderInfo, MetadataItem,
    Notifier, ScannedEntry, ShutdownReport, Stats,
};

pub(crate) enum Request {
    Command(Command),
    Shutdown(Instant, Sender<ShutdownReport>),
}

/// Handle to the engine's unbounded command channel.
pub struct EngineHandle {
    sender: Sender<Request>,
    thread: Option<JoinHandle<()>>,
}

impl EngineHandle {
    /// Enqueues a command without waiting for the coordinator.
    pub fn send(&self, command: Command) {
        let _ = self.sender.send(Request::Command(command));
    }

    /// Shuts down the engine and reports sidecars left unwritten after the flush window.
    pub fn shutdown(mut self, flush_timeout: Duration) -> ShutdownReport {
        self.stop(flush_timeout)
    }

    fn stop(&mut self, flush_timeout: Duration) -> ShutdownReport {
        let Some(thread) = self.thread.take() else {
            return ShutdownReport::default();
        };
        let (reply, report) = bounded(1);
        let now = Instant::now();
        let deadline = now.checked_add(flush_timeout).unwrap_or(now);
        let _ = self.sender.send(Request::Shutdown(deadline, reply));
        let result = report.recv().unwrap_or_default();
        let _ = thread.join();
        result
    }
}

impl Drop for EngineHandle {
    fn drop(&mut self) {
        let _ = self.stop(Duration::from_secs(3));
    }
}

/// Starts the coordinator and returns the command handle and event receiver.
pub fn start(config: EngineConfig, notify: Notifier) -> (EngineHandle, Receiver<Event>) {
    let (sender, requests) = unbounded();
    let (events, receiver) = unbounded();
    let actor_events = events.clone();
    let startup_error_notify = notify.clone();
    let thread = match thread::Builder::new()
        .name("cullr-coordinator".into())
        .spawn(move || coordinator::run(config, notify, actor_events, &requests))
    {
        Ok(thread) => Some(thread),
        Err(error) => {
            let _ = events.send(Event::Error {
                message: format!("could not start the engine: {error}"),
            });
            startup_error_notify();
            None
        }
    };
    (EngineHandle { sender, thread }, receiver)
}
