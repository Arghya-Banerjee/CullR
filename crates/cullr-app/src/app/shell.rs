//! Workspace panels and their bindings to the app session.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use cullr_core::ViewMode;
use cullr_engine::Command;
use egui::{Context, Frame, Margin, Rect, SidePanel, TopBottomPanel, UiBuilder, pos2, vec2};

use crate::{
    state::layout,
    theme,
    ui::{self, widgets, workspace},
};

use super::{CullrApp, Open};

impl CullrApp {
    pub(super) fn status_bar(&mut self, ctx: &Context) {
        TopBottomPanel::bottom("status_bar")
            .exact_height(layout::STATUS_HEIGHT)
            .frame(Frame::NONE.fill(theme::STATUS).inner_margin(Margin::symmetric(12, 0)))
            .show(ctx, |ui| {
                widgets::top_rule(ui, ui.max_rect().expand2(vec2(12.0, 0.0)));
                workspace::photo_status(
                    ui,
                    &self.session,
                    self.xmp_pending,
                    self.read_only,
                    self.session.id.is_some_and(|session| self.exit.has_failed(session)),
                    &mut self.config.ui.filmstrip_collapsed,
                );
            });
    }

    pub(super) fn action_toolbar(&mut self, ctx: &Context) {
        TopBottomPanel::bottom("action_toolbar")
            .exact_height(layout::TOOLBAR_HEIGHT)
            .frame(Frame::NONE.fill(theme::PANEL))
            .show(ctx, |ui| {
                let bounds = ui.max_rect();
                widgets::top_rule(ui, bounds);
                widgets::bottom_rule(ui, bounds);
                let controls = bounds.shrink2(vec2(14.0, 5.0));
                let action = ui.scope_builder(UiBuilder::new().max_rect(controls), |ui| {
                    ui.set_clip_rect(ui.clip_rect().intersect(bounds));
                    workspace::toolbar(
                        ui,
                        &self.session,
                        self.config.view.mode,
                        &self.keys,
                        &mut self.config.ui.auto_advance,
                    )
                }).inner;
                if let Some(action) = action {
                    self.action(ctx, action, false);
                }
            });
    }

    pub(super) fn left_sidebar(&mut self, ctx: &Context) {
        let reveal_filters = std::mem::take(&mut self.layout.reveal_filters);
        if reveal_filters {
            self.layout.focus = false;
            self.config.ui.left_rail_collapsed = false;
        }
        if self.layout.focus {
            return;
        }
        if self.config.ui.left_rail_collapsed {
            SidePanel::left("folders_collapsed")
                .exact_width(20.0)
                .show(ctx, |ui| {
                    if ui.small_button("▸").on_hover_text("Expand left sidebar").clicked() {
                        self.config.ui.left_rail_collapsed = false;
                    }
                });
            return;
        }
        let width = f32::from(self.config.ui.left_rail_width);
        SidePanel::left("left_sidebar")
            .exact_width(width)
            .resizable(false)
            .frame(Frame::NONE.fill(theme::PANEL))
            .show(ctx, |ui| {
                let rail = ui.max_rect();
                let grip = Rect::from_min_max(pos2(rail.right() - 5.0, rail.top()), rail.right_bottom());
                let brand = Rect::from_min_max(
                    rail.min,
                    pos2(rail.right(), rail.top() + layout::WORKSPACE_HEIGHT),
                );
                ui.scope_builder(UiBuilder::new().max_rect(brand), |ui| {
                    ui::chrome::brand(ui, self.title_icon.as_ref());
                    let collapse = Rect::from_center_size(
                        pos2(brand.right() - 19.0, brand.center().y),
                        vec2(21.0, 24.0),
                    );
                    if ui.put(collapse, egui::Button::new("◂").frame(false))
                        .on_hover_text("Collapse left sidebar")
                        .clicked()
                    {
                        self.config.ui.left_rail_collapsed = true;
                    }
                });
                let footer_height = 64.0;
                let footer_top = (rail.bottom() - footer_height).max(brand.bottom());
                let body = Rect::from_min_max(
                    pos2(rail.left() + 12.0, brand.bottom() + 8.0),
                    pos2(rail.right() - 10.0, footer_top - 5.0),
                );
                if body.is_positive() {
                    ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
                        ui.set_clip_rect(ui.clip_rect().intersect(body));
                        self.folders_panel(ui, reveal_filters);
                    });
                }
                let footer = Rect::from_min_max(
                    pos2(rail.left(), footer_top),
                    rail.right_bottom(),
                );
                if footer.height() >= footer_height {
                    widgets::top_rule(ui, footer);
                    ui.scope_builder(UiBuilder::new().max_rect(footer.shrink2(vec2(14.0, 8.0))), |ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        widgets::size_slider(ui, &mut self.config.ui.grid_thumb_size, 80..=400, 20, "Grid");
                        let max = layout::filmstrip_thumb_max(self.config.ui.filmstrip_height);
                        widgets::size_slider(ui, &mut self.config.ui.filmstrip_thumb_size, 48..=max, 1, "Filmstrip");
                    });
                }
                ui::chrome::splitter(ui, grip, &mut self.config.ui.left_rail_width, ui::chrome::SplitEdge::LeftRail);
            });
    }

    pub(super) fn right_inspector(&mut self, ctx: &Context) {
        if self.layout.focus {
            return;
        }
        if self.config.ui.right_rail_collapsed {
            SidePanel::right("info_collapsed")
                .exact_width(20.0)
                .show(ctx, |ui| {
                    if ui.small_button("◂").clicked() {
                        self.config.ui.right_rail_collapsed = false;
                    }
                });
        } else {
            let width = f32::from(self.config.ui.right_rail_width);
            SidePanel::right("right_inspector")
                .exact_width(width)
                .resizable(false)
                .frame(Frame::NONE.fill(theme::PANEL).inner_margin(Margin::symmetric(14, 11)))
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("info_scroll")
                        .show(ui, |ui| {
                            let active = self.session.selection.active();
                            let id = ui.make_persistent_id("Histogram");
                            egui::collapsing_header::CollapsingState::load_with_default_open(
                                ui.ctx(), id, true,
                            )
                                .show_header(ui, |ui| {
                                    ui.label(widgets::section("HISTOGRAM"));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui
                                            .add(egui::Button::new("▸").frame(false))
                                            .on_hover_text("Collapse right rail")
                                            .clicked()
                                        {
                                            self.config.ui.right_rail_collapsed = true;
                                        }
                                    });
                                })
                                .body(|ui| {
                                    let data = active
                                        .and_then(|id| self.histogram.get(&id))
                                        .map(Arc::as_ref);
                                    let exif = active
                                        .and_then(|id| self.session.catalog.entry(id))
                                        .and_then(|entry| entry.exif.as_ref());
                                    ui::inspector::histogram(ui, data, exif);
                                });
                            ui.separator();
                            egui::CollapsingHeader::new(widgets::section("FILE & CAMERA"))
                                .id_salt("File and camera")
                                .default_open(true)
                                .show(ui, |ui| workspace::info(ui, &self.session));
                            let targets = self.session.targets(self.config.view.mode);
                            let edits = self.metadata.show(
                                ui,
                                &self.session,
                                &targets,
                                &mut self.config.files.recent_keywords,
                            );
                            for edit in edits {
                                self.commit_edit(edit);
                            }
                        });
                    let rect = ui.max_rect();
                    ui::chrome::splitter(
                        ui,
                        Rect::from_min_max(
                            pos2(rect.left() - 14.0, rect.top() - 11.0),
                            pos2(rect.left() - 8.0, rect.bottom() + 11.0),
                        ),
                        &mut self.config.ui.right_rail_width,
                        ui::chrome::SplitEdge::RightRail,
                    );
                });
        }
    }

    fn folders_panel(&mut self, ui: &mut egui::Ui, reveal_filters: bool) {
        egui::ScrollArea::vertical()
            .id_salt("folders_scroll")
            .show(ui, |ui| {
                if self.config.view.mode != ViewMode::Grid {
                    egui::CollapsingHeader::new("Navigator")
                        .default_open(true)
                        .show(ui, |ui| {
                            let texture = self
                                .session
                                .selection
                                .active()
                                .and_then(|id| ui::compare::texture(&self.textures, id));
                            ui::inspector::navigator(ui, texture, &mut self.loupe, self.loupe_rect);
                            if self.config.view.mode == ViewMode::Compare {
                                self.compare.set_viewport(self.loupe);
                            }
                        });
                }
                let folders = ui.make_persistent_id("Folders");
                egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), folders, true)
                    .show_header(ui, |ui| {
                        ui.label(widgets::section("FOLDERS"));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("+").on_hover_text("Open folder").clicked() {
                                self.open_dialog(ui.ctx());
                            }
                        });
                    })
                    .body(|ui| {
                        let now = Instant::now();
                        if self
                            .folders
                            .last_drives
                            .is_none_or(|last| now.duration_since(last) >= Duration::from_secs(5))
                        {
                            self.send(Command::ListDrives);
                            self.folders.last_drives = Some(now);
                        }
                        ui.ctx().request_repaint_after(Duration::from_secs(5));
                        let actions = self.folders.show(
                            ui,
                            &mut self.config.files,
                            self.session.root.as_deref(),
                        );
                        for path in actions.list {
                            self.send(Command::ListSubfolders { path });
                        }
                        if let Some(path) = actions.explorer {
                            self.spawn_helper("cullr-explorer", move || {
                                let _ =
                                    std::process::Command::new("explorer.exe").arg(path).spawn();
                            });
                        }
                        if let Some(folder) = actions.open {
                            self.open(Open {
                                folder,
                                select: None,
                            });
                        } else if actions.rescan
                            && let Some(folder) = self.session.root.clone()
                        {
                            let select = self
                                .session
                                .selection
                                .active()
                                .and_then(|id| self.session.catalog.entry(id))
                                .map(|entry| entry.path.clone());
                            self.open(Open { folder, select });
                        }
                    });
                ui.separator();
                let filters = egui::CollapsingHeader::new(widgets::section("FILTERS"))
                    .id_salt("Filters")
                    .open(reveal_filters.then_some(true))
                    .default_open(true)
                    .show(ui, |ui| {
                        if ui::filters::show(ui, &mut self.session.query, &self.session.rating_counts) {
                            self.session.mark_dirty();
                        }
                    });
                if reveal_filters {
                    filters.header_response.scroll_to_me(Some(egui::Align::Min));
                }
            });
    }
}
