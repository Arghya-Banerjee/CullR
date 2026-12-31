//! Pinned, recent and lazily expanded folder rows.

use std::{
    collections::{HashMap, HashSet, hash_map::Entry},
    path::{Path, PathBuf},
};

use cullr_core::FilesConfig;
use cullr_engine::{DriveInfo, FolderInfo};
use egui::{Align2, FontId, Rect, Sense, Ui, WidgetInfo, WidgetType, pos2, vec2};

use crate::{icons, theme, ui::widgets};

#[derive(Default)]
pub(crate) struct Folders {
    drives: Vec<DriveInfo>,
    drive_requests: Option<usize>,
    children: HashMap<PathBuf, Vec<FolderInfo>>,
    expanded: HashSet<PathBuf>,
    pending: HashMap<PathBuf, Listing>,
}

#[derive(PartialEq, Eq)]
enum Listing {
    Current,
    Stale,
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
    depth: u8,
}

impl Folders {
    /// The current drive snapshot for volume checks in the app.
    pub(crate) fn drives(&self) -> &[DriveInfo] {
        &self.drives
    }

    pub(crate) fn request_drives(&mut self, refresh: bool) -> bool {
        if !refresh && self.drive_requests.is_some() {
            return false;
        }
        *self.drive_requests.get_or_insert(0) += 1;
        true
    }

    pub(crate) fn finish_drives(&mut self, drives: Vec<DriveInfo>) {
        if let Some(pending) = &mut self.drive_requests
            && *pending > 0
        {
            *pending -= 1;
            // The coordinator replies in request order. Only show the newest snapshot.
            if *pending == 0 {
                self.drives = drives;
            }
        }
    }

    pub(crate) fn refresh(&mut self) {
        self.drives.clear();
        self.children.clear();
        // Wait for each outstanding reply before requesting that path again.
        for listing in self.pending.values_mut() {
            *listing = Listing::Stale;
        }
    }

    pub(crate) fn finish_listing(&mut self, path: PathBuf, children: Vec<FolderInfo>) {
        if self.pending.remove(&path) == Some(Listing::Current) {
            self.children.insert(path, children);
        }
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        settings: &mut FilesConfig,
        active: Option<&Path>,
    ) -> FolderActions {
        let mut actions = FolderActions::default();
        actions.rescan |= folder_switch(ui, &mut settings.include_subfolders, "Include subfolders");
        actions.rescan |= folder_switch(ui, &mut settings.group_raw_jpeg, "Group RAW+JPEG");
        ui.add_space(4.0);
        let groups: [(&str, icons::Icon, Vec<PathBuf>); 3] = [
            ("Pinned", icons::draw_pin, settings.pinned_folders.clone()),
            ("Recent", icons::draw_clock, settings.recent_folders.clone()),
            (
                "Drives",
                icons::draw_hard_drive,
                self.drives.iter().map(|drive| drive.root.clone()).collect(),
            ),
        ];
        for (heading, icon, list) in groups {
            ui.push_id(heading, |ui| {
                let unpinned = active.filter(|path| {
                    heading == "Pinned"
                        && !settings
                            .pinned_folders
                            .iter()
                            .any(|pinned| pinned.as_path() == *path)
                });
                let action = unpinned.map(|_| widgets::HeaderAction {
                    icon: icons::draw_plus,
                    label: "Pin the current folder",
                });
                let header = widgets::subgroup_header(ui, heading, icon, action);
                if header.action
                    && let Some(path) = unpinned
                {
                    settings.pinned_folders.push(path.to_owned());
                }
                if header.open {
                    for path in &list {
                        self.row(
                            ui,
                            settings,
                            active,
                            FolderRow {
                                path,
                                count: None,
                                expandable: true,
                                depth: 0,
                            },
                            &mut actions,
                        );
                    }
                }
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
            depth,
        } = row;
        ui.push_id(path, |ui| {
            let (_, space) = ui.allocate_space(vec2(ui.available_width(), 26.0));
            let inset = (14.0 + 14.0 * f32::from(depth)).min((space.width() - 88.0).max(0.0));
            let mut left = space.left() + inset;
            if expandable {
                let expanded = self.expanded.contains(path);
                let icon: icons::Icon = if expanded {
                    icons::draw_chevron_down
                } else {
                    icons::draw_chevron_right
                };
                let toggle = widgets::icon_rect(pos2(left + 8.0, space.center().y), 16.0);
                let label = if expanded {
                    "Collapse folder"
                } else {
                    "Expand folder"
                };
                if widgets::icon_button_at(
                    ui,
                    toggle,
                    icon,
                    "",
                    label,
                    widgets::IconButtonStyle::Ghost,
                )
                .on_hover_text(label)
                .clicked()
                    && !self.expanded.remove(path)
                {
                    self.expanded.insert(path.to_owned());
                }
                left = toggle.right() + 1.0;
            }
            let bounds = Rect::from_min_max(pos2(left, space.top()), space.max);
            let id = ui.make_persistent_id("open");
            let response = ui
                .interact(bounds, id, Sense::click())
                .on_hover_text(path.display().to_string());
            let name = path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy();
            let selected = active == Some(path);
            response.widget_info(|| {
                WidgetInfo::selected(
                    WidgetType::SelectableLabel,
                    ui.is_enabled(),
                    selected,
                    name.as_ref(),
                )
            });
            if response.clicked() {
                actions.open = Some(path.to_owned());
            }
            if selected || response.hovered() || response.has_focus() {
                ui.painter().rect_filled(
                    bounds,
                    6,
                    if selected {
                        theme::ELEVATED
                    } else {
                        theme::HOVER
                    },
                );
            }
            let icon: icons::Icon = if self.drives.iter().any(|drive| drive.root == path) {
                icons::draw_hard_drive
            } else {
                icons::draw_folder
            };
            let mut text = bounds;
            if let Some(count) = count {
                let galley = ui.painter().layout_no_wrap(
                    count.to_string(),
                    FontId::monospace(11.0),
                    theme::SECTION,
                );
                text.max.x = (text.right() - galley.size().x - 10.0).max(text.left());
                let pos = Align2::RIGHT_CENTER
                    .align_size_within_rect(galley.size(), bounds.translate(vec2(-4.0, 0.0)))
                    .min;
                ui.painter()
                    .with_clip_rect(bounds)
                    .galley(pos, galley, theme::SECTION);
            }
            widgets::icon_label_row(
                ui,
                text,
                icon,
                &name,
                if selected {
                    theme::PRIMARY
                } else {
                    theme::SECONDARY
                },
            );
            response.context_menu(|ui| {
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
            if expandable && self.expanded.contains(path) {
                if let Some(children) = self.children.get(path).cloned() {
                    for child in &children {
                        self.row(
                            ui,
                            settings,
                            active,
                            FolderRow {
                                path: &child.path,
                                count: Some(child.image_count),
                                expandable: child.has_children,
                                depth: depth.saturating_add(1),
                            },
                            actions,
                        );
                    }
                } else if let Entry::Vacant(entry) = self.pending.entry(path.to_owned()) {
                    entry.insert(Listing::Current);
                    actions.list.push(path.to_owned());
                }
            }
        });
    }
}

fn folder_switch(ui: &mut Ui, value: &mut bool, label: &str) -> bool {
    let (row, mut response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response
        .widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), *value, label));

    let track = Rect::from_center_size(pos2(row.right() - 15.0, row.center().y), vec2(30.0, 16.0));
    let painter = ui.painter();
    widgets::surface(
        painter,
        track,
        99,
        if *value {
            theme::ACCENT
        } else {
            theme::ACTIVE_BORDER
        },
        if response.has_focus() {
            theme::PRIMARY
        } else {
            theme::CONTROL_BORDER
        },
    );
    let knob_x = if *value {
        track.right() - 8.0
    } else {
        track.left() + 8.0
    };
    painter.circle_filled(pos2(knob_x, track.center().y), 6.0, theme::PRIMARY);
    painter
        .with_clip_rect(Rect::from_min_max(
            row.min,
            pos2(track.left() - 4.0, row.bottom()),
        ))
        .text(
            pos2(row.left(), row.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(12.5),
            theme::PRIMARY,
        );
    response.changed()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use cullr_engine::FolderInfo;

    use super::{Folders, Listing};

    #[test]
    fn refresh_drops_cached_and_in_flight_children() {
        let path = PathBuf::from("photos");
        let cached = PathBuf::from("archive");
        let reply = vec![FolderInfo {
            path: path.join("removed"),
            name: "removed".into(),
            image_count: 1,
            has_children: false,
        }];
        let mut folders = Folders::default();
        folders.expanded.insert(path.clone());
        folders.children.insert(cached, Vec::new());
        folders.pending.insert(path.clone(), Listing::Current);

        folders.refresh();
        assert!(folders.expanded.contains(&path));
        assert!(folders.children.is_empty());

        folders.finish_listing(path.clone(), reply);
        assert!(!folders.pending.contains_key(&path));
        assert!(folders.children.is_empty());

        folders.pending.insert(path.clone(), Listing::Current);
        folders.finish_listing(path.clone(), Vec::new());
        assert!(folders.children.get(&path).is_some_and(Vec::is_empty));
    }

    #[test]
    fn only_initial_load_and_refresh_request_drives() {
        let mut folders = Folders::default();
        assert!(folders.request_drives(false));
        assert!(!folders.request_drives(false));
        assert!(folders.request_drives(true));
        folders.finish_drives(Vec::new());
        assert_eq!(folders.drive_requests, Some(1));
        folders.finish_drives(Vec::new());
        assert!(!folders.request_drives(false));
    }
}
