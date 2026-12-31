//! Shortcut help and safe-delete confirmation.

use std::collections::BTreeMap;

use cullr_core::{Action, ImageId, Keymap, PickStatus, ViewMode};
use cullr_engine::DeleteMode;
use egui::{Context, Id, Key, Modal, ScrollArea};

use crate::state::session::Session;

pub(crate) fn delete_targets(session: &Session, mode: ViewMode) -> (Vec<ImageId>, bool) {
    let targets = session.targets(mode);
    if mode == ViewMode::Survey || !targets.is_empty() {
        return (targets, false);
    }
    let rejected = session
        .view
        .iter()
        .copied()
        .filter(|&id| {
            session
                .catalog
                .metadata(id)
                .is_some_and(|metadata| metadata.pick == PickStatus::Rejected)
        })
        .collect();
    (rejected, true)
}

pub(crate) struct DeleteDialog {
    pub(crate) ids: Vec<ImageId>,
    pub(crate) rejected: bool,
    pub(crate) recycle_bin: bool,
}

pub(crate) enum DeleteDecision {
    Stay,
    Cancel,
    Move(DeleteMode),
}

pub(crate) fn confirm(ctx: &Context, dialog: &DeleteDialog) -> DeleteDecision {
    let mut decision = DeleteDecision::Stay;
    Modal::new(Id::new("safe_delete")).show(ctx, |ui| {
        ui.heading(if dialog.rejected {
            "Move rejected photos"
        } else {
            "Move selected photos"
        });
        ui.label(format!(
            "{} photos, including RAW+JPEG companions and eligible XMP sidecars.",
            dialog.ids.len()
        ));
        if !dialog.recycle_bin {
            ui.label("This volume has no available Recycle Bin.");
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Cancel").clicked() {
                decision = DeleteDecision::Cancel;
            }
            if dialog.recycle_bin && ui.button("Move to Recycle Bin").clicked() {
                decision = DeleteDecision::Move(DeleteMode::RecycleBin);
            }
            if ui.button("Move to _Rejected folder").clicked() {
                decision = DeleteDecision::Move(DeleteMode::MoveToRejected);
            }
        });
    });
    if ctx.input(|input| input.key_pressed(Key::Escape)) {
        DeleteDecision::Cancel
    } else {
        decision
    }
}

pub(crate) fn help(ctx: &Context, keymap: &Keymap) -> bool {
    let mut groups = BTreeMap::<&str, BTreeMap<&str, Vec<String>>>::new();
    for (chord, action) in keymap.bindings() {
        groups
            .entry(group(action))
            .or_default()
            .entry(action.config_name())
            .or_default()
            .push(chord.to_string());
    }
    let mut close = false;
    Modal::new(Id::new("shortcut_help")).show(ctx, |ui| {
        ui.heading("Keyboard shortcuts");
        crate::ui::widgets::scroll(ui, ScrollArea::vertical().max_height(440.0), |ui| {
            for (group, commands) in groups {
                ui.strong(group);
                egui::Grid::new(group).striped(false).show(ui, |ui| {
                    for (name, mut chords) in commands {
                        chords.sort_unstable();
                        ui.label(name.replace('_', " "));
                        ui.monospace(chords.join(", "));
                        ui.end_row();
                    }
                });
            }
        });
        close = ui.button("Close").clicked();
    });
    close || ctx.input(|input| input.key_pressed(Key::Escape))
}

fn group(action: Action) -> &'static str {
    match action {
        Action::NextPhoto
        | Action::PrevPhoto
        | Action::GridUp
        | Action::GridDown
        | Action::OpenSelected => "Navigation",
        Action::SetRating(_)
        | Action::ToggleLabel(_)
        | Action::Pick
        | Action::Reject
        | Action::Unflag
        | Action::Undo
        | Action::Redo => "Culling",
        Action::ViewGrid
        | Action::ViewLoupe
        | Action::ViewCompare
        | Action::ViewSurvey
        | Action::SurveyRemove
        | Action::SurveyRestore
        | Action::ToggleZoom
        | Action::ToggleExifOverlay => "Views",
        Action::OpenFolder | Action::Delete => "Files",
        _ => "Workspace",
    }
}
