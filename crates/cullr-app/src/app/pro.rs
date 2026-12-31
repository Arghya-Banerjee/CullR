//! Compare focus, pro dialogs and batch edits.

use std::{collections::HashSet, path::PathBuf};

use cullr_core::{Direction, Edit, ImageId};
use cullr_engine::Command;
use egui::Context;

use crate::ui::dialogs::{self, DeleteDecision, DeleteDialog};

use super::CullrApp;

impl CullrApp {
    pub(super) fn reconcile_compare(&mut self) {
        let view = &self.session.view;
        let catalog = &self.session.catalog;
        let from_survey = self.compare_from_survey;
        self.compare.reconcile(view, |id| {
            if from_survey {
                catalog.entry(id).is_some()
            } else {
                view.contains(&id)
            }
        });
        self.sync_compare_focus();
    }

    pub(super) fn move_compare_candidate(&mut self, direction: isize) {
        if self.compare_from_survey {
            let shortlist: Vec<_> = self.session.survey.members().collect();
            self.compare.move_candidate(&shortlist, direction);
        } else {
            self.compare.move_candidate(&self.session.view, direction);
        }
        self.sync_compare_focus();
    }

    pub(super) fn sync_compare_focus(&mut self) {
        if let Some(id) = self.compare.active()
            && self.session.selection.active() != Some(id)
        {
            self.session.selection.click(id);
        }
    }

    pub(super) fn commit_edit(&mut self, edit: Edit) {
        self.apply_edit(&edit, Direction::Forward);
        self.session.history.push(edit);
    }

    pub(super) fn ask_delete(&mut self) {
        let (ids, rejected) = dialogs::delete_targets(&self.session, self.config.view.mode);
        if ids.is_empty() {
            return;
        }
        let recycle_bin = self.session.root.as_ref().is_some_and(|root| {
            let root = root.to_string_lossy().to_lowercase();
            self.folders.drives().iter().any(|drive| {
                drive.has_recycle_bin
                    && root.starts_with(&drive.root.to_string_lossy().to_lowercase())
            })
        });
        self.delete_dialog = Some(DeleteDialog {
            ids,
            rejected,
            recycle_bin,
        });
    }

    pub(super) fn modal_dialogs(&mut self, ctx: &Context) {
        if self.shortcut_help && dialogs::help(ctx, &self.keys) {
            self.shortcut_help = false;
        }
        if let Some(dialog) = self.delete_dialog.take() {
            match dialogs::confirm(ctx, &dialog) {
                DeleteDecision::Stay => self.delete_dialog = Some(dialog),
                DeleteDecision::Cancel => {}
                DeleteDecision::Move(mode) => {
                    if let Some(session) = self.session.id {
                        self.send(Command::Delete {
                            session,
                            items: dialog.ids,
                            mode,
                        });
                    }
                }
            }
        }
    }

    pub(super) fn delete_finished(&mut self, removed: &[ImageId], failed: &[(PathBuf, String)]) {
        let mut records = HashSet::new();
        for &id in removed {
            if let Some(entry) = self.session.catalog.remove(id) {
                records.insert(entry.sidecar);
                self.session.survey.discard(id);
                self.histogram.remove(&id);
                self.textures.invalidate(id);
            }
        }
        records.retain(|&id| self.session.catalog.sidecar(id).is_none());
        self.session.history.forget_sidecars(&records);
        self.session.total = self.session.catalog.view_items(false).count();
        self.session.mark_dirty();
        self.bridge.clear();
        if let Some((path, reason)) = failed.first() {
            self.banner = Some(format!(
                "{} file moves failed. {}: {reason}",
                failed.len(),
                path.display()
            ));
        }
    }
}
