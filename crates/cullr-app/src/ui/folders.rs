//! Pinned, recent and lazily expanded folder rows.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::Instant,
};

use cullr_core::FilesConfig;
use cullr_engine::{DriveInfo, FolderInfo};
use egui::{
    Align2, FontId, Rect, Sense, Stroke, StrokeKind, Ui, WidgetInfo, WidgetType, pos2, vec2,
};

use crate::{theme, ui::{photo::clipped_text, widgets}};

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
        actions.rescan |= folder_switch(ui, &mut settings.include_subfolders, "Include subfolders");
        actions.rescan |= folder_switch(ui, &mut settings.group_raw_jpeg, "Group RAW+JPEG");
        ui.add_space(4.0);
        for (heading, list) in [
            ("Pinned", settings.pinned_folders.clone()),
            ("Recent", settings.recent_folders.clone()),
            (
                "Drives",
                self.drives.iter().map(|drive| drive.root.clone()).collect(),
            ),
        ] {
            let id = ui.make_persistent_id(heading);
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true)
                .show_header(ui, |ui| {
                    if heading == "Pinned" {
                        let (pin, _) = ui.allocate_exact_size(vec2(12.0, 16.0), Sense::hover());
                        let tip = pin.center() + vec2(-4.0, 5.0);
                        let head = pin.center() + vec2(2.0, -3.0);
                        let stroke = Stroke::new(1.0_f32, theme::SECTION);
                        ui.painter().line_segment([tip, head], stroke);
                        ui.painter().line_segment([head - vec2(3.0, 2.0), head + vec2(3.0, 2.0)], stroke);
                    }
                    ui.label(egui::RichText::new(heading).color(theme::SECONDARY));
                    if heading == "Pinned"
                        && let Some(path) = active
                        && !settings.pinned_folders.iter().any(|pinned| pinned == path)
                    {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("+").on_hover_text("Pin the current folder").clicked() {
                                settings.pinned_folders.push(path.to_owned());
                            }
                        });
                    }
                })
                .body(|ui| {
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
                    && ui
                        .selectable_label(false, if expanded { "▾" } else { "▸" })
                        .on_hover_text(if expanded { "Collapse" } else { "Expand" })
                        .clicked()
                    && !self.expanded.remove(path)
                {
                    self.expanded.insert(path.to_owned());
                }
                let name = path
                    .file_name()
                    .unwrap_or(path.as_os_str())
                    .to_string_lossy();
                let (bounds, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
                let row = response.on_hover_text(path.display().to_string());
                row.widget_info(|| {
                    WidgetInfo::selected(
                        WidgetType::SelectableLabel,
                        ui.is_enabled(),
                        active == Some(path),
                        name.as_ref(),
                    )
                });
                if row.clicked() {
                    actions.open = Some(path.to_owned());
                }
                let selected = active == Some(path);
                let painter = ui.painter().with_clip_rect(bounds);
                if selected || row.hovered() || row.has_focus() {
                    painter.rect_filled(bounds, 6, if selected { theme::ELEVATED } else { theme::HOVER });
                }
                let center = pos2(bounds.left() + 11.0, bounds.center().y);
                if self.drives.iter().any(|drive| drive.root == path) {
                    let body = Rect::from_center_size(center, vec2(13.0, 8.0));
                    let stroke = Stroke::new(1.0_f32, theme::SECTION);
                    painter.rect_stroke(body, 1, stroke, StrokeKind::Inside);
                    painter.circle_filled(body.right_bottom() - vec2(3.0, 3.0), 1.0, theme::SECTION);
                } else {
                    widgets::folder(&painter, center, vec2(13.0, 8.0));
                }
                let count_width = if count.is_some() { 32.0 } else { 4.0 };
                let text = Rect::from_min_max(
                    bounds.min + vec2(21.0, 0.0),
                    pos2(
                        (bounds.right() - count_width).max(bounds.left() + 22.0),
                        bounds.bottom(),
                    ),
                );
                clipped_text(&painter, text, &name, theme::PRIMARY, Align2::LEFT_CENTER);
                if let Some(count) = count {
                    painter.text(
                        pos2(bounds.right() - 4.0, bounds.center().y),
                        Align2::RIGHT_CENTER,
                        count.to_string(),
                        FontId::proportional(11.0),
                        theme::SECONDARY,
                    );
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

fn folder_switch(ui: &mut Ui, value: &mut bool, label: &str) -> bool {
    let (row, mut response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), *value, label)
    });

    let track = Rect::from_center_size(pos2(row.right() - 15.0, row.center().y), vec2(30.0, 16.0));
    let painter = ui.painter();
    widgets::surface(
        painter,
        track,
        99,
        if *value { theme::ACCENT } else { theme::ACTIVE_BORDER },
        if response.has_focus() { theme::PRIMARY } else { theme::CONTROL_BORDER },
    );
    let knob_x = if *value { track.right() - 8.0 } else { track.left() + 8.0 };
    painter.circle_filled(pos2(knob_x, track.center().y), 6.0, theme::PRIMARY);
    painter
        .with_clip_rect(Rect::from_min_max(row.min, pos2(track.left() - 4.0, row.bottom())))
        .text(
            pos2(row.left(), row.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(12.5),
            theme::PRIMARY,
        );
    response.changed()
}
