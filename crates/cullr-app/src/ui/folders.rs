//! Pinned, recent and lazily expanded folder rows.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::Instant,
};

use cullr_core::FilesConfig;
use cullr_engine::{DriveInfo, FolderInfo};
use egui::{RichText, Ui};

use crate::theme;

#[derive(Default)]
pub(crate) struct Folders {
    pub(crate) drives: Vec<DriveInfo>,
    pub(crate) children: HashMap<PathBuf, Vec<FolderInfo>>,
    pub(crate) last_drives: Option<Instant>,
    expanded: HashSet<PathBuf>,
    requested: HashSet<PathBuf>,
}

#[derive(Default)]
pub(crate) struct FolderActions {
    pub(crate) open: Option<PathBuf>,
    pub(crate) list: Vec<PathBuf>,
    pub(crate) explorer: Option<PathBuf>,
    pub(crate) rescan: bool,
}

#[derive(Clone, Copy)]
struct FolderRow<'a> {
    path: &'a Path,
    count: Option<u32>,
    expandable: bool,
}

impl Folders {
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        settings: &mut FilesConfig,
        active: Option<&Path>,
    ) -> FolderActions {
        let mut actions = FolderActions::default();
        actions.rescan |= ui
            .checkbox(&mut settings.include_subfolders, "Include subfolders")
            .changed();
        actions.rescan |= ui
            .checkbox(&mut settings.group_raw_jpeg, "Group RAW + JPEG")
            .changed();
        ui.separator();
        for (heading, list) in [
            ("Pinned", settings.pinned_folders.clone()),
            ("Recent", settings.recent_folders.clone()),
            (
                "Drives",
                self.drives.iter().map(|drive| drive.root.clone()).collect(),
            ),
        ] {
            ui.push_id(heading, |ui| {
                egui::CollapsingHeader::new(heading)
                    .default_open(true)
                    .show(ui, |ui| {
                        for path in &list {
                            self.row(
                                ui,
                                settings,
                                active,
                                FolderRow {
                                    path,
                                    count: None,
                                    expandable: true,
                                },
                                &mut actions,
                            );
                        }
                    });
            });
        }
        actions
    }

    fn row(
        &mut self,
        ui: &mut Ui,
        settings: &mut FilesConfig,
        active: Option<&Path>,
        row: FolderRow<'_>,
        actions: &mut FolderActions,
    ) {
        let FolderRow {
            path,
            count,
            expandable,
        } = row;
        let expanded = self.expanded.contains(path);
        ui.push_id(path, |ui| {
            ui.horizontal(|ui| {
                if expandable
                    && ui.small_button(if expanded { "▾" } else { "▸" }).clicked()
                    && !self.expanded.remove(path)
                {
                    self.expanded.insert(path.to_owned());
                }
                let name = path
                    .file_name()
                    .unwrap_or(path.as_os_str())
                    .to_string_lossy();
                let row = ui
                    .selectable_label(active == Some(path), name)
                    .on_hover_text(path.display().to_string());
                if row.clicked() {
                    actions.open = Some(path.to_owned());
                }
                if let Some(count) = count {
                    ui.label(RichText::new(count.to_string()).color(theme::SECONDARY));
                }
                row.context_menu(|ui| {
                    if ui.button("Open").clicked() {
                        actions.open = Some(path.to_owned());
                        ui.close();
                    }
                    let pinned = settings.pinned_folders.iter().any(|pinned| pinned == path);
                    if ui.button(if pinned { "Unpin" } else { "Pin" }).clicked() {
                        if pinned {
                            settings.pinned_folders.retain(|pinned| pinned != path);
                        } else {
                            settings.pinned_folders.push(path.to_owned());
                        }
                        ui.close();
                    }
                    if ui.button("Show in Explorer").clicked() {
                        actions.explorer = Some(path.to_owned());
                        ui.close();
                    }
                });
            });
            if self.expanded.contains(path) {
                if let Some(children) = self.children.get(path).cloned() {
                    ui.indent("children", |ui| {
                        for child in &children {
                            self.row(
                                ui,
                                settings,
                                active,
                                FolderRow {
                                    path: &child.path,
                                    count: Some(child.image_count),
                                    expandable: child.has_children,
                                },
                                actions,
                            );
                        }
                    });
                } else if self.requested.insert(path.to_owned()) {
                    actions.list.push(path.to_owned());
                }
            }
        });
    }
}
