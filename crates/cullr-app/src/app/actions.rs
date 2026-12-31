//! UI actions, culling edits and folder dialogs.

use cullr_core::{Action, Direction, Edit, PickStatus, ViewMode, edit};
use cullr_engine::Command;
use cullr_xmp::XmpPatch;
use egui::{Context, vec2};

use crate::state::viewport::Viewport;

use super::{CullrApp, Open};

impl CullrApp {
    pub(super) fn open_dialog(&mut self, ctx: &Context) {
        let ctx = ctx.clone();
        let output = self.open_sender.clone();
        let initial = self.session.root.clone();
        self.spawn_helper("cullr-dialog", move || {
            let mut dialog = rfd::FileDialog::new().set_title("Open Folder");
            if let Some(initial) = initial {
                dialog = dialog.set_directory(initial);
            }
            if let Some(folder) = dialog.pick_folder() {
                let _ = output.send(Open {
                    folder,
                    select: None,
                });
                ctx.request_repaint();
            }
        });
    }

    pub(super) fn handle_drops(&mut self, ctx: &Context) {
        let Some(path) = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .find_map(|file| file.path.clone())
        }) else {
            return;
        };
        let ctx = ctx.clone();
        let output = self.open_sender.clone();
        self.spawn_helper("cullr-drop", move || {
            let request = match std::fs::metadata(&path) {
                Ok(metadata) if metadata.is_dir() => Some(Open {
                    folder: path,
                    select: None,
                }),
                Ok(metadata) if metadata.is_file() => path
                    .parent()
                    .map(std::path::Path::to_owned)
                    .map(|folder| Open {
                        folder,
                        select: Some(path),
                    }),
                Ok(_) => None,
                Err(error) => {
                    tracing::warn!(path = %path.display(), %error, "could not inspect dropped path");
                    // Submit the path to the normal folder opener so it can show the error.
                    Some(Open {
                        folder: path,
                        select: None,
                    })
                }
            };
            if let Some(request) = request {
                let _ = output.send(request);
                ctx.request_repaint();
            }
        });
    }

    pub(super) fn spawn_helper(&mut self, name: &str, work: impl FnOnce() + Send + 'static) {
        match std::thread::Builder::new().name(name.into()).spawn(work) {
            Ok(thread) => self.helpers.push(thread),
            Err(error) => tracing::warn!(%error, name, "could not start UI helper"),
        }
    }

    pub(super) fn reap_helpers(&mut self) {
        let mut index = 0;
        while index < self.helpers.len() {
            if self.helpers[index].is_finished() {
                let _ = self.helpers.swap_remove(index).join();
            } else {
                index += 1;
            }
        }
    }

    pub(super) fn open(&mut self, request: Open) {
        let path = request.folder.clone();
        self.config.files.remember_folder(&path);
        self.opening.request(request);
        self.send(Command::OpenFolder {
            path,
            include_subfolders: self.config.files.include_subfolders,
            group_raw_jpeg: self.config.files.group_raw_jpeg,
        });
    }

    pub(super) fn folder_to_reload(&self) -> Option<Open> {
        self.opening.latest().cloned().or_else(|| {
            let folder = self.session.root.clone()?;
            let select = self.select_after_open.clone().or_else(|| {
                self.session
                    .selection
                    .active()
                    .and_then(|id| self.session.catalog.entry(id))
                    .map(|entry| entry.path.clone())
            });
            Some(Open { folder, select })
        })
    }

    pub(super) fn set_mode(&mut self, mode: ViewMode) {
        let previous = self.config.view.mode;
        if mode == previous {
            return;
        }
        self.compare_from_survey = false;
        match mode {
            ViewMode::Survey => {
                self.session
                    .survey
                    .seed(&self.session.selection, &self.session.view);
            }
            ViewMode::Compare if previous == ViewMode::Survey => {
                let Some(pair) = self.session.survey.compare_pair() else {
                    return;
                };
                self.compare_from_survey = true;
                self.loupe = Viewport::default();
                self.compare
                    .start_pair(pair, self.session.survey.active(), self.loupe);
            }
            ViewMode::Compare => {
                self.compare.start(
                    self.session.selection.active(),
                    &self.session.view,
                    self.loupe,
                );
            }
            ViewMode::Loupe if previous == ViewMode::Survey => {
                if let Some(id) = self.session.survey.active() {
                    self.session.selection.click(id);
                    self.loupe = Viewport::default();
                }
            }
            ViewMode::Grid | ViewMode::Loupe => {}
        }
        self.config.view.mode = mode;
        self.layout.last_active_scroll = None;
    }

    pub(super) fn action(&mut self, ctx: &Context, action: Action, extend: bool) {
        let targets = self.session.targets(self.config.view.mode);
        let edit = match action {
            Action::SetRating(value) => edit::set_rating(&self.session.catalog, &targets, value),
            Action::Pick => edit::set_pick(&self.session.catalog, &targets, PickStatus::Picked),
            Action::Reject => edit::set_pick(&self.session.catalog, &targets, PickStatus::Rejected),
            Action::Unflag => {
                edit::set_pick(&self.session.catalog, &targets, PickStatus::Unflagged)
            }
            Action::ToggleLabel(color) => {
                edit::toggle_label(&self.session.catalog, &targets, color)
            }
            _ => {
                self.workspace_action(ctx, action, extend);
                return;
            }
        };
        if let Some(edit) = edit {
            let before = self.session.selection.active();
            self.apply_edit(&edit, Direction::Forward);
            self.session.history.push(edit);
            self.session.rebuild();
            if targets.len() == 1
                && self.config.ui.auto_advance
                && self.config.view.mode != ViewMode::Survey
                && self.session.selection.active() == before
            {
                if self.config.view.mode == ViewMode::Compare {
                    self.move_compare_candidate(1);
                } else {
                    self.move_selection(1, false);
                }
            }
        }
    }

    fn workspace_action(&mut self, ctx: &Context, action: Action, extend: bool) {
        match action {
            Action::NextPhoto if self.config.view.mode == ViewMode::Compare => {
                self.move_compare_candidate(1);
            }
            Action::PrevPhoto if self.config.view.mode == ViewMode::Compare => {
                self.move_compare_candidate(-1);
            }
            Action::GridUp if self.config.view.mode == ViewMode::Compare => {
                self.compare.swap();
                self.sync_compare_focus();
            }
            Action::NextPhoto if self.config.view.mode == ViewMode::Survey => {
                self.session.survey.step(1);
            }
            Action::PrevPhoto if self.config.view.mode == ViewMode::Survey => {
                self.session.survey.step(-1);
            }
            Action::GridUp if self.config.view.mode == ViewMode::Survey => {
                self.session
                    .survey
                    .step(-(self.layout.columns.max(1) as isize));
            }
            Action::GridDown if self.config.view.mode == ViewMode::Survey => {
                self.session
                    .survey
                    .step(self.layout.columns.max(1) as isize);
            }
            Action::SurveyRemove if self.config.view.mode == ViewMode::Survey => {
                if let Some(id) = self.session.survey.active() {
                    self.session.survey.remove(id);
                }
            }
            Action::SurveyRestore if self.config.view.mode == ViewMode::Survey => {
                self.session.survey.restore();
            }
            Action::NextPhoto => self.move_selection(1, extend),
            Action::PrevPhoto => self.move_selection(-1, extend),
            Action::GridUp if self.config.view.mode == ViewMode::Grid => {
                self.move_selection(-(self.layout.columns.max(1) as isize), extend);
            }
            Action::GridDown if self.config.view.mode == ViewMode::Grid => {
                self.move_selection(self.layout.columns.max(1) as isize, extend);
            }
            Action::ViewGrid => self.set_mode(ViewMode::Grid),
            Action::ViewCompare => self.set_mode(ViewMode::Compare),
            Action::ViewSurvey => self.set_mode(ViewMode::Survey),
            Action::ToggleExifOverlay => {
                self.config.ui.show_exif_overlay = !self.config.ui.show_exif_overlay;
            }
            Action::ShowShortcutHelp => self.shortcut_help = !self.shortcut_help,
            Action::Delete => self.ask_delete(),
            Action::ViewLoupe | Action::OpenSelected => self.set_mode(ViewMode::Loupe),
            Action::ToggleFocusMode => self.layout.focus = !self.layout.focus,
            Action::ToggleAutoAdvance => self.config.ui.auto_advance = !self.config.ui.auto_advance,
            Action::TogglePerformanceOverlay => self.perf = !self.perf,
            Action::OpenFolder => self.open_dialog(ctx),
            Action::SelectAll if self.config.view.mode != ViewMode::Survey => {
                self.session.selection.select_all(&self.session.view);
            }
            Action::FocusSearch => self.search_focus = true,
            Action::Escape => {
                if ctx.wants_keyboard_input() {
                    ctx.memory_mut(|memory| {
                        if let Some(id) = memory.focused() {
                            memory.surrender_focus(id);
                        }
                    });
                } else if self.config.view.mode != ViewMode::Survey {
                    self.session.selection.clear();
                }
            }
            Action::Undo => {
                if let Some(edit) = self.session.history.undo().cloned() {
                    self.apply_edit(&edit, Direction::Backward);
                }
            }
            Action::Redo => {
                if let Some(edit) = self.session.history.redo().cloned() {
                    self.apply_edit(&edit, Direction::Forward);
                }
            }
            Action::ToggleZoom if self.config.view.mode != ViewMode::Survey => {
                if let Some(texture) = self.display_texture() {
                    let size = vec2(texture.dimensions.0 as f32, texture.dimensions.1 as f32);
                    if self.loupe_rect.is_positive() {
                        let position = self.loupe.anchor(self.loupe_rect, ctx.pointer_hover_pos());
                        self.loupe
                            .toggle(self.loupe_rect, size, ctx.pixels_per_point(), position);
                        if self.config.view.mode == ViewMode::Compare {
                            self.compare.set_viewport(self.loupe);
                        }
                    }
                }
            }
            Action::GrowThumbnails | Action::ShrinkThumbnails => {
                let grow = action == Action::GrowThumbnails;
                let change = if grow { 20 } else { -20 };
                if self.config.view.mode == ViewMode::Grid {
                    self.config.ui.grid_thumb_size = self
                        .config
                        .ui
                        .grid_thumb_size
                        .saturating_add_signed(change)
                        .clamp(80, 400);
                } else {
                    self.config.ui.filmstrip_thumb_size = self
                        .config
                        .ui
                        .filmstrip_thumb_size
                        .saturating_add_signed(change / 2)
                        .clamp(
                            48,
                            super::layout::filmstrip_thumb_max(self.config.ui.filmstrip_height),
                        );
                }
            }
            _ => {}
        }
    }

    pub(super) fn move_selection(&mut self, delta: isize, extend: bool) {
        if extend {
            if let Some(index) = self
                .session
                .selection
                .active()
                .and_then(|id| self.session.view.iter().position(|&item| item == id))
            {
                let index = index
                    .saturating_add_signed(delta)
                    .min(self.session.view.len() - 1);
                self.session
                    .selection
                    .shift_click(self.session.view[index], &self.session.view);
            }
        } else {
            self.session
                .selection
                .move_active(&self.session.view, delta);
        }
    }

    pub(super) fn apply_edit(&mut self, edit: &Edit, direction: Direction) {
        let Some(session) = self.session.id else {
            return;
        };
        if self.session.should_rebuild_edit(edit) {
            self.session.mark_dirty();
        }
        for (id, intent) in self.session.catalog.apply_edit(edit, direction) {
            self.local_edits.insert(id);
            if let Some(sidecar) = self.session.catalog.sidecar(id) {
                let sidecar = sidecar.path.clone();
                let patch = XmpPatch::from(&intent);
                self.exit.track(session, &sidecar, &patch, self.read_only);
                if !self.read_only {
                    self.send(Command::WriteXmp {
                        session,
                        sidecar,
                        patch,
                    });
                }
            }
        }
    }
}
