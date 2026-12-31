//! Close interception and retry of unwritten sidecar patches.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::Duration,
};

use crossbeam_channel::{Receiver, bounded};
use cullr_core::SessionId;
use cullr_engine::{EngineHandle, ShutdownReport};
use cullr_xmp::XmpPatch;
use egui::{Context, Id, Modal, ViewportCommand};

#[derive(Clone)]
struct Pending {
    session: SessionId,
    patch: XmpPatch,
    failed: bool,
}

#[derive(Default)]
pub(super) struct Exit {
    journal: HashMap<PathBuf, Pending>,
    operation: Option<Receiver<ShutdownReport>>,
    thread: Option<std::thread::JoinHandle<()>>,
    closing: bool,
    allow_close: bool,
}

impl Exit {
    pub(super) fn track(
        &mut self,
        session: SessionId,
        path: &Path,
        patch: &XmpPatch,
        blocked: bool,
    ) {
        self.journal
            .entry(path.to_owned())
            .and_modify(|existing| {
                existing.session = session;
                existing.patch = std::mem::take(&mut existing.patch).merge(patch.clone());
                existing.failed = blocked;
            })
            .or_insert_with(|| Pending {
                session,
                patch: patch.clone(),
                failed: blocked,
            });
    }

    pub(super) fn failed(&mut self, path: &Path) {
        if let Some(pending) = self.journal.get_mut(path) {
            pending.failed = true;
        }
    }

    pub(super) fn has_failed(&self, session: SessionId) -> bool {
        self.journal
            .values()
            .any(|pending| pending.session == session && pending.failed)
    }

    pub(super) fn synced(&mut self, session: SessionId) {
        self.journal
            .retain(|_, pending| pending.session != session || pending.failed);
    }

    pub(super) fn frame(&mut self, ctx: &Context, engine: &mut Option<EngineHandle>) -> bool {
        if self
            .thread
            .as_ref()
            .is_some_and(std::thread::JoinHandle::is_finished)
            && let Some(thread) = self.thread.take()
        {
            let _ = thread.join();
        }
        if self.allow_close {
            return true;
        }
        if ctx.input(|input| input.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if !self.closing {
                self.closing = true;
                if let Some(engine) = engine.take() {
                    self.start(ctx, move || engine.shutdown(Duration::from_secs(3)));
                }
            }
        }
        if !self.closing {
            return false;
        }
        if let Some(receiver) = &self.operation {
            match receiver.try_recv() {
                Ok(report) => {
                    self.operation = None;
                    let paths: HashSet<_> = report.unwritten.into_iter().collect();
                    self.journal
                        .retain(|path, pending| pending.failed || paths.contains(path));
                }
                Err(crossbeam_channel::TryRecvError::Disconnected) => {
                    self.operation = None;
                }
                Err(crossbeam_channel::TryRecvError::Empty) => {
                    Modal::new(Id::new("flush_xmp")).show(ctx, |ui| {
                        ui.label("Finishing XMP writes…");
                    });
                    return true;
                }
            }
        }
        if self.journal.is_empty() {
            self.allow_close = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return true;
        }

        let mut retry = false;
        let mut quit = false;
        Modal::new(Id::new("unsaved_xmp")).show(ctx, |ui| {
            ui.heading("Unsaved XMP changes");
            ui.label(format!(
                "{} sidecars could not be saved yet.",
                self.journal.len()
            ));
            ui.horizontal(|ui| {
                retry = ui.button("Retry").clicked();
                quit = ui.button("Quit anyway").clicked();
            });
        });
        if retry {
            let work = self.journal.clone();
            for pending in self.journal.values_mut() {
                pending.failed = false;
            }
            self.start(ctx, move || {
                let toolkit = format!("Cullr {}", env!("CARGO_PKG_VERSION"));
                let unwritten = work.into_iter().filter_map(|(path, pending)| {
                    match cullr_xmp::apply_patch(&path, &pending.patch, &toolkit) {
                        Ok(_) => None,
                        Err(error) => {
                            tracing::error!(%error, path = %path.display(), "sidecar retry failed");
                            Some(path)
                        }
                    }
                }).collect();
                ShutdownReport { unwritten }
            });
        }
        if quit {
            for path in self.journal.keys() {
                tracing::error!(path = %path.display(), "unsaved sidecar on exit");
            }
            self.allow_close = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        true
    }

    fn start(&mut self, ctx: &Context, work: impl FnOnce() -> ShutdownReport + Send + 'static) {
        let (reply, receiver) = bounded(1);
        let ctx = ctx.clone();
        if let Ok(thread) = std::thread::Builder::new()
            .name("cullr-exit-flush".into())
            .spawn(move || {
                let _ = reply.send(work());
                ctx.request_repaint();
            })
        {
            self.thread = Some(thread);
            self.operation = Some(receiver);
        }
    }
}
