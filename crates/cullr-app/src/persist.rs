//! Coalesced config saves on a dedicated thread.

use std::{
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, unbounded};
use cullr_core::{Config, ConfigStore};

pub(crate) struct Persistence {
    store: ConfigStore,
    sender: Option<Sender<Config>>,
    thread: Option<JoinHandle<()>>,
}

impl Persistence {
    pub(crate) fn new(store: ConfigStore) -> Self {
        let (sender, receiver) = unbounded();
        let worker_store = store.clone();
        let thread = thread::Builder::new()
            .name("cullr-config".into())
            .spawn(move || run(&worker_store, &receiver))
            .ok();
        Self {
            store,
            sender: Some(sender),
            thread,
        }
    }

    pub(crate) fn schedule(&self, config: &Config) {
        if let Some(sender) = &self.sender {
            let _ = sender.send(config.clone());
        }
    }

    pub(crate) fn finish(&mut self, config: &Config) {
        drop(self.sender.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        save(&self.store, config);
    }
}

fn run(store: &ConfigStore, receiver: &Receiver<Config>) {
    let mut last = None::<Instant>;
    while let Ok(mut config) = receiver.recv() {
        if let Some(last) = last {
            let deadline = last + Duration::from_secs(1);
            loop {
                match receiver.recv_deadline(deadline) {
                    Ok(latest) => config = latest,
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => {
                        save(store, &config);
                        return;
                    }
                }
            }
        }
        save(store, &config);
        last = Some(Instant::now());
    }
}

fn save(store: &ConfigStore, config: &Config) {
    if let Err(error) = store.save(config) {
        tracing::warn!(%error, "configuration save failed");
    }
}
