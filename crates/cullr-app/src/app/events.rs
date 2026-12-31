//! Apply bounded event batches and forward viewport changes.

use std::time::{Duration, Instant};

use cullr_core::{ImageId, Product, SortKey, ViewMode};
use cullr_engine::Event;
use egui::{Context, Rect, vec2};

use super::CullrApp;
use crate::{bridge::SurveyRequest, state::layout, textures::Texture};

impl CullrApp {
    pub(super) fn receive(&mut self, ctx: &Context) {
        while let Ok(open) = self.open_receiver.try_recv() {
            self.open(open);
        }
        let started = Instant::now();
        self.drained = 0;
        while self.drained < 256 && started.elapsed() < Duration::from_millis(4) {
            let Ok(event) = self.events.try_recv() else {
                break;
            };
            self.event(event);
            self.drained += 1;
        }
        if !self.events.is_empty() {
            ctx.request_repaint();
        }
        self.session.rebuild();
        if let Some(path) = &self.select_after_open
            && (self.session.focus_path(path) || !self.session.indexing)
        {
            self.select_after_open = None;
        }
    }

    fn event(&mut self, event: Event) {
        match event {
            Event::FolderOpened { session, root } => {
                let Some(open) = self.opening.acknowledge() else {
                    return;
                };
                self.select_after_open = open.select;
                self.config.files.remember_folder(&root);
                if self.session.id.is_some() {
                    self.banner = None;
                }
                self.session.begin(session, root);
                self.folder_preview_since = Some(Instant::now());
                self.session.query.grouped = self.config.files.group_raw_jpeg;
                self.textures.clear();
                self.bridge.clear();
                self.layout.last_active_scroll = None;
                self.histogram.clear();
                self.metadata = crate::ui::metadata::MetadataEditor::default();
                self.compare = crate::ui::compare::Compare::default();
                self.compare_from_survey = false;
                if self.config.view.mode == ViewMode::Survey {
                    self.config.view.mode = ViewMode::Grid;
                }
                self.delete_dialog = None;
                self.codec_notice = false;
                self.read_only = false;
                self.xmp_pending = 0;
                self.local_edits.clear();
            }
            Event::ScanBatch { session, entries } if self.session.id == Some(session) => {
                self.session.add(entries);
            }
            Event::ScanFinished { session, total, .. } if self.session.id == Some(session) => {
                self.session.total = total;
                self.session.indexing = false;
            }
            Event::MetadataBatch { session, items } if self.session.id == Some(session) => {
                self.session.loaded_metadata =
                    (self.session.loaded_metadata + items.len()).min(self.session.total);
                for (id, exif, xmp) in items {
                    if let Some(exif) = exif {
                        self.session.catalog.set_exif(id, exif);
                        if self.session.query.sort == SortKey::CaptureTime {
                            self.session.mark_dirty();
                        }
                    }
                    if let Some(xmp) = xmp
                        && let Some(sidecar) =
                            self.session.catalog.entry(id).map(|entry| entry.sidecar)
                        && !self.local_edits.contains(&sidecar)
                    {
                        self.session
                            .catalog
                            .set_metadata_from_disk(sidecar, xmp.to_library_metadata());
                        self.session.mark_dirty();
                    }
                }
            }
            Event::Thumb {
                session,
                id,
                bucket,
                image,
            } if self.session.id == Some(session) => {
                self.record_first_preview();
                self.textures.queue((id, Product::Thumb(bucket)), image);
            }
            Event::Display {
                session,
                id,
                image,
                histogram,
                ..
            } if self.session.id == Some(session) => {
                if self.histogram.len() >= 256 && !self.histogram.contains_key(&id) {
                    let victim = self
                        .histogram
                        .keys()
                        .copied()
                        .find(|&item| Some(item) != self.session.selection.active());
                    if let Some(victim) = victim {
                        self.histogram.remove(&victim);
                    }
                }
                self.record_first_preview();
                self.histogram.insert(id, histogram);
                self.textures.queue((id, Product::Display(0)), image);
            }
            Event::Full { session, id, image } if self.session.id == Some(session) => {
                self.textures.queue((id, Product::Full), image);
            }
            Event::DecodeFailed {
                session,
                id,
                reason,
                codec_missing,
            } if self.session.id == Some(session) => {
                if codec_missing && !self.codec_notice {
                    self.banner = Some(reason.clone());
                    self.codec_notice = true;
                }
                self.session.catalog.set_decode_failed(id, Some(reason));
            }
            Event::XmpStatus { session, pending } => {
                if pending == 0 {
                    self.exit.synced(session);
                }
                if self.session.id == Some(session) {
                    self.xmp_pending = pending;
                    if pending == 0 && !self.read_only {
                        self.local_edits.clear();
                    }
                }
            }
            Event::FolderReadOnly { session, .. } if self.session.id == Some(session) => {
                self.show_read_only();
            }
            Event::XmpWriteFailed {
                session,
                sidecar,
                read_only,
            } => {
                self.exit.failed(&sidecar);
                if self.session.id == Some(session) {
                    if read_only {
                        self.banner = Some(format!(
                            "Could not write {}. Changes are kept in memory.",
                            sidecar.display()
                        ));
                    } else {
                        self.banner = Some(format!("Could not save {}", sidecar.display()));
                    }
                }
            }
            Event::DeleteFinished {
                session,
                removed,
                failed,
            } if self.session.id == Some(session) => {
                self.delete_finished(&removed, &failed);
            }
            Event::DriveDisconnected { session, root } if self.session.id == Some(session) => {
                self.banner = Some(format!("Drive disconnected: {}", root.display()));
            }
            Event::DriveReconnected { session, root } if self.session.id == Some(session) => {
                self.banner = Some(format!("Drive reconnected: {}", root.display()));
                self.bridge.clear();
            }
            Event::FsChanges {
                session,
                added,
                removed,
                renamed,
                modified_images,
                sidecars_changed,
            } if self.session.id == Some(session) => {
                for path in removed {
                    if let Some(id) = self.session.catalog.by_path(&path).map(|entry| entry.id) {
                        self.session.catalog.remove(id);
                        self.session.survey.discard(id);
                        self.textures.invalidate(id);
                    }
                }
                for (old, new) in renamed {
                    if let Some(id) = self.session.catalog.by_path(&old).map(|entry| entry.id) {
                        let sidecar = cullr_xmp::sidecar_path_for(&new);
                        self.session.catalog.rename(id, new, sidecar);
                        self.textures.invalidate(id);
                    }
                }
                for path in modified_images {
                    if let Some(id) = self.session.catalog.by_path(&path).map(|entry| entry.id) {
                        self.textures.invalidate(id);
                        self.session.catalog.set_decode_failed(id, None);
                    }
                }
                self.session.add(added);
                for (path, xmp) in sidecars_changed {
                    if let Some(id) = self.session.catalog.sidecar_id(&path)
                        && !self.local_edits.contains(&id)
                    {
                        self.session.catalog.set_metadata_from_disk(
                            id,
                            xmp.map_or_else(cullr_core::LibraryMetadata::default, |data| {
                                data.to_library_metadata()
                            }),
                        );
                    }
                }
                self.bridge.clear();
                self.session.mark_dirty();
            }
            Event::Drives { drives } => self.folders.finish_drives(drives),
            Event::Subfolders { path, children } => {
                self.folders.finish_listing(path, children);
            }
            Event::Stats { stats } => self.stats = stats,
            Event::Error { message } => self.banner = Some(message),
            _ => {}
        }
    }

    fn record_first_preview(&mut self) {
        if let Some(started) = self.folder_preview_since.take() {
            tracing::debug!(elapsed = ?started.elapsed(), "first folder preview delivered");
        }
    }

    fn show_read_only(&mut self) {
        self.read_only = true;
        self.banner =
            Some("This folder is read-only. Cullr keeps ratings and labels in memory.".into());
    }

    pub(super) fn display_texture(&self) -> Option<&Texture> {
        let id = self.session.selection.active()?;
        self.textures
            .get(id, Product::Full)
            .or_else(|| self.textures.get(id, Product::Display(0)))
    }

    pub(super) fn request_products(
        &mut self,
        ctx: &Context,
        visible: Vec<ImageId>,
        overscan: Vec<ImageId>,
        size: f32,
        survey: Option<SurveyRequest>,
    ) {
        let Some(engine) = &self.engine else { return };
        let dpi = ctx.pixels_per_point();
        let screen = ctx
            .input(|input| input.viewport().monitor_size)
            .unwrap_or_else(|| ctx.content_rect().size());
        let edge = (screen.x.max(screen.y) * dpi).clamp(256.0, 16_384.0) as u32;
        let full = matches!(self.config.view.mode, ViewMode::Loupe | ViewMode::Compare)
            && self.display_texture().is_some_and(|texture| {
                let dims = vec2(texture.dimensions.0 as f32, texture.dimensions.1 as f32);
                let bounds = self.loupe.image_rect(self.loupe_rect, dims, dpi);
                (bounds.width() * dpi > texture.pixels.0 as f32 + 1.0
                    || bounds.height() * dpi > texture.pixels.1 as f32 + 1.0)
                    && texture.pixels != texture.dimensions
            });
        let compare = (self.config.view.mode == ViewMode::Compare)
            .then(|| self.compare.pair())
            .flatten();
        if let Some(session) = self.session.id {
            self.bridge.survey(engine, session, survey);
        }
        if self.config.view.mode != ViewMode::Survey {
            self.bridge
                .navigate(engine, &self.session, &self.config, edge, full, compare);
        }
        if let Some(session) = self.session.id {
            self.bridge.thumbs(
                engine,
                session,
                visible,
                overscan,
                layout::bucket(size, dpi),
            );
        }
    }

    pub(super) fn persist_frame(&mut self, ctx: &Context) {
        self.session.persist_view(&mut self.config);
        let (outer, inner, maximized) = ctx.input(|input| {
            let vp = input.viewport();
            (vp.outer_rect, vp.inner_rect, vp.maximized.unwrap_or(false))
        });
        self.config.window.maximized = maximized;
        if !maximized {
            if let Some(Rect { min, .. }) = outer {
                self.config.window.x = min.x.round() as i32;
                self.config.window.y = min.y.round() as i32;
            }
            if let Some(inner) = inner {
                self.config.window.width = inner.width().max(1.0).round() as u16;
                self.config.window.height = inner.height().max(1.0).round() as u16;
            }
        }
        // A folder-scoped Survey or its Compare visit should not become a startup mode.
        let mode = self.config.view.mode;
        if mode == ViewMode::Survey || self.compare_from_survey {
            self.config.view.mode = self.persisted.view.mode;
        }
        if self.config != self.persisted {
            self.persistence.schedule(&self.config);
            self.persisted = self.config.clone();
        }
        self.config.view.mode = mode;
    }
}
