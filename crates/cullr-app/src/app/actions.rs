//! UI actions, culling edits and folder dialogs.

use cullr_core::{Action, Direction, Edit, PickStatus, ViewMode, edit};
use cullr_engine::Command;
use cullr_xmp::XmpPatch;
use egui::{Context, vec2};

use super::{CullrApp, Open};

impl CullrApp {
    pub(super) fn open_dialog(&self, ctx: &Context) {
        let ctx = ctx.clone();
        let output = self.open_sender.clone();
        let initial = self.session.root.clone();
        let _ = std::thread::Builder::new().name("cullr-dialog".into()).spawn(move || {
            let mut dialog = rfd::FileDialog::new().set_title("Open Folder");
            if let Some(initial) = initial {
                dialog = dialog.set_directory(initial);
            }
            if let Some(folder) = dialog.pick_folder() {
                let _ = output.send(Open { folder, select: None });
                ctx.request_repaint();
            }
        });
    }

    pub(super) fn handle_drops(&self, ctx: &Context) {
        let Some(path) = ctx.input(|input| input.raw.dropped_files.iter().find_map(|file| file.path.clone())) else { return };
        let ctx = ctx.clone();
        let output = self.open_sender.clone();
        let _ = std::thread::Builder::new().name("cullr-drop".into()).spawn(move || {
            let request = if path.is_dir() { Some(Open { folder: path, select: None }) }
                else { path.parent().map(|parent| parent.to_owned()).map(|folder| Open { folder, select: Some(path) }) };
            if let Some(request) = request {
                let _ = output.send(request);
                ctx.request_repaint();
            }
        });
    }

    pub(super) fn open(&mut self, request: Open) {
        let Open { folder, select } = request;
        self.requested = Some(folder.clone());
        self.select_after_open = select;
        self.config.files.remember_folder(&folder);
        self.send(Command::OpenFolder {
            path: folder,
            include_subfolders: self.config.files.include_subfolders,
            group_raw_jpeg: self.config.files.group_raw_jpeg,
        });
    }

    pub(super) fn set_mode(&mut self, mode: ViewMode) {
        if mode != self.config.view.mode {
            self.config.view.mode = mode;
            self.layout.last_active_scroll = None;
        }
    }

    pub(super) fn action(&mut self, ctx: &Context, action: Action, extend: bool) {
        let targets = self.session.targets(self.config.view.mode);
        let edit = match action {
            Action::SetRating(value) => edit::set_rating(&self.session.catalog, &targets, value),
            Action::Pick => edit::set_pick(&self.session.catalog, &targets, PickStatus::Picked),
            Action::Reject => edit::set_pick(&self.session.catalog, &targets, PickStatus::Rejected),
            Action::Unflag => edit::set_pick(&self.session.catalog, &targets, PickStatus::Unflagged),
            Action::ToggleLabel(color) => edit::toggle_label(&self.session.catalog, &targets, color),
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
            if targets.len() == 1 && self.config.ui.auto_advance && self.session.selection.active() == before {
                self.move_selection(1, false);
            }
        }
    }

    fn workspace_action(&mut self, ctx: &Context, action: Action, extend: bool) {
        match action {
            Action::NextPhoto => self.move_selection(1, extend),
            Action::PrevPhoto => self.move_selection(-1, extend),
            Action::GridUp if self.config.view.mode == ViewMode::Grid => self.move_selection(-(self.layout.columns.max(1) as isize), extend),
            Action::GridDown if self.config.view.mode == ViewMode::Grid => self.move_selection(self.layout.columns.max(1) as isize, extend),
            Action::ViewGrid => self.set_mode(ViewMode::Grid),
            Action::ViewLoupe | Action::OpenSelected => self.set_mode(ViewMode::Loupe),
            Action::ToggleFocusMode => self.layout.focus = !self.layout.focus,
            Action::ToggleAutoAdvance => self.config.ui.auto_advance = !self.config.ui.auto_advance,
            Action::TogglePerformanceOverlay => self.perf = !self.perf,
            Action::OpenFolder => self.open_dialog(ctx),
            Action::SelectAll => self.session.selection.select_all(&self.session.view),
            Action::FocusSearch => self.search_focus = true,
            Action::Escape => {
                if ctx.wants_keyboard_input() {
                    ctx.memory_mut(|memory| {
                        if let Some(id) = memory.focused() { memory.surrender_focus(id); }
                    });
                } else {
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
            Action::ToggleZoom => {
                if let Some(texture) = self.display_texture() {
                    let size = vec2(texture.dimensions.0 as f32, texture.dimensions.1 as f32);
                    if self.loupe_rect.is_positive() {
                        let position = self.loupe.anchor(self.loupe_rect, ctx.pointer_hover_pos());
                        self.loupe.toggle(self.loupe_rect, size, ctx.pixels_per_point(), position);
                    }
                }
            }
            Action::GrowThumbnails | Action::ShrinkThumbnails => {
                let grow = action == Action::GrowThumbnails;
                let change = if grow { 20 } else { -20 };
                if self.config.view.mode == ViewMode::Grid {
                    self.config.ui.grid_thumb_size = self.config.ui.grid_thumb_size.saturating_add_signed(change).clamp(80, 400);
                } else {
                    self.config.ui.filmstrip_thumb_size = self.config.ui.filmstrip_thumb_size.saturating_add_signed(change / 2)
                        .clamp(48, self.config.ui.filmstrip_height.saturating_sub(36).max(48));
                }
            }
            _ => {}
        }
    }

    pub(super) fn move_selection(&mut self, delta: isize, extend: bool) {
        if extend {
            if let Some(index) = self.session.selection.active().and_then(|id| self.session.view.iter().position(|&item| item == id)) {
                let index = index.saturating_add_signed(delta).min(self.session.view.len() - 1);
                self.session.selection.shift_click(self.session.view[index], &self.session.view);
            }
        } else {
            self.session.selection.move_active(&self.session.view, delta);
        }
    }

    pub(super) fn apply_edit(&mut self, edit: &Edit, direction: Direction) {
        let Some(session) = self.session.id else { return };
        if self.session.should_rebuild_edit(edit) {
            self.session.mark_dirty();
        }
        for (id, intent) in self.session.catalog.apply_edit(edit, direction) {
            self.local_edits.insert(id);
            if let Some(sidecar) = self.session.catalog.sidecar(id) {
                self.send(Command::WriteXmp { session, sidecar: sidecar.path.clone(), patch: XmpPatch::from(&intent) });
            }
        }
    }
}
