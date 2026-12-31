//! Workspace panels and their bindings to the app session.

use std::sync::Arc;

use cullr_core::{Filter, ViewMode};
use cullr_engine::Command;
use egui::{
    Context, Frame, Rect, ScrollArea, SidePanel, TopBottomPanel, Ui, UiBuilder, pos2, vec2,
};

use crate::{
    icons,
    state::layout,
    theme,
    ui::{self, widgets, workspace},
};

use super::{CullrApp, Open};

impl CullrApp {
    pub(super) fn status_bar(&self, ctx: &Context) {
        TopBottomPanel::bottom("status_bar")
            .exact_height(layout::STATUS_HEIGHT)
            .show_separator_line(false)
            .frame(Frame::NONE.fill(theme::STATUS))
            .show(ctx, |ui| {
                let bounds = ui.max_rect();
                widgets::top_rule(ui, bounds);
                ui.scope_builder(
                    UiBuilder::new().max_rect(bounds.shrink2(vec2(12.0, 0.0))),
                    |ui| {
                        workspace::photo_status(
                            ui,
                            &self.session,
                            self.xmp_pending,
                            self.read_only,
                            self.session
                                .id
                                .is_some_and(|session| self.exit.has_failed(session)),
                        );
                    },
                );
            });
    }

    pub(super) fn action_toolbar(&mut self, ctx: &Context) {
        TopBottomPanel::bottom("action_toolbar")
            .exact_height(layout::TOOLBAR_HEIGHT)
            .show_separator_line(false)
            .frame(Frame::NONE.fill(theme::PANEL))
            .show(ctx, |ui| {
                let bounds = ui.max_rect();
                widgets::top_rule(ui, bounds);
                let controls = bounds.shrink2(vec2(14.0, 4.0));
                let action = ui
                    .scope_builder(UiBuilder::new().max_rect(controls), |ui| {
                        ui.set_clip_rect(ui.clip_rect().intersect(bounds));
                        workspace::toolbar::show(
                            ui,
                            &self.session,
                            self.config.view.mode,
                            &self.keys,
                            &mut self.config.ui.auto_advance,
                        )
                    })
                    .inner;
                if let Some(action) = action {
                    self.action(ctx, action, false);
                }
            });
    }

    pub(super) fn left_sidebar(&mut self, ctx: &Context) {
        SidePanel::left("left_sidebar")
            .exact_width(f32::from(self.config.ui.left_rail_width))
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE.fill(theme::PANEL))
            .show(ctx, |ui| {
                let rail = ui.max_rect();
                ui.set_min_height(rail.height());
                let brand = Rect::from_min_max(
                    rail.min,
                    pos2(rail.right(), rail.top() + layout::WORKSPACE_HEIGHT),
                );
                ui.scope_builder(UiBuilder::new().max_rect(brand), |ui| {
                    ui::chrome::brand(ui, self.title_icon.as_ref());
                    widgets::bottom_rule(ui, brand);
                });
                let footer_height = 68.0;
                let footer_top = (rail.bottom() - footer_height).max(brand.bottom());
                let body = Rect::from_min_max(
                    pos2(rail.left() + 12.0, brand.bottom() + 8.0),
                    pos2(rail.right() - 14.0, footer_top - 5.0),
                );
                if body.is_positive() {
                    ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
                        ui.set_clip_rect(ui.clip_rect().intersect(body));
                        self.folders_panel(ui);
                    });
                }
                let footer = Rect::from_min_max(pos2(rail.left(), footer_top), rail.right_bottom());
                if footer.height() >= footer_height {
                    widgets::top_rule(ui, footer);
                    let sliders = footer.shrink2(vec2(14.0, 10.0));
                    ui.scope_builder(UiBuilder::new().max_rect(sliders), |ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        widgets::size_slider(
                            ui,
                            &mut self.config.ui.grid_thumb_size,
                            80..=400,
                            20,
                            "Grid",
                        );
                        let max = layout::filmstrip_thumb_max(self.config.ui.filmstrip_height);
                        widgets::size_slider(
                            ui,
                            &mut self.config.ui.filmstrip_thumb_size,
                            48..=max,
                            1,
                            "Filmstrip",
                        );
                    });
                }
                let grip =
                    Rect::from_min_max(pos2(rail.right() - 5.0, rail.top()), rail.right_bottom());
                ui::chrome::splitter(
                    ui,
                    grip,
                    &mut self.config.ui.left_rail_width,
                    ui::chrome::SplitEdge::LeftRail,
                );
            });
    }

    pub(super) fn right_inspector(&mut self, ctx: &Context) {
        SidePanel::right("right_inspector")
            .exact_width(f32::from(self.config.ui.right_rail_width))
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE.fill(theme::PANEL))
            .show(ctx, |ui| {
                let rail = ui.max_rect();
                ui.set_min_height(rail.height());
                let body = rail.shrink2(vec2(14.0, 10.0));
                ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
                    ui.set_clip_rect(ui.clip_rect().intersect(body));
                    widgets::scroll(ui, ScrollArea::vertical().id_salt("info_scroll"), |ui| {
                        if widgets::section_header(ui, "HISTOGRAM", true, None).open {
                            let active = self.session.selection.active();
                            let data = active
                                .and_then(|id| self.histogram.get(&id))
                                .map(Arc::as_ref);
                            let exif = active
                                .and_then(|id| self.session.catalog.entry(id))
                                .and_then(|entry| entry.exif.as_ref());
                            ui::inspector::histogram(ui, data, exif);
                        }
                        ui.separator();
                        if widgets::section_header(ui, "FILE & CAMERA", true, None).open {
                            workspace::info(ui, &self.session);
                        }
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
                });
                let grip = Rect::from_min_max(rail.min, pos2(rail.left() + 5.0, rail.bottom()));
                ui::chrome::splitter(
                    ui,
                    grip,
                    &mut self.config.ui.right_rail_width,
                    ui::chrome::SplitEdge::RightRail,
                );
            });
    }

    fn folders_panel(&mut self, ui: &mut Ui) {
        widgets::scroll(ui, ScrollArea::vertical().id_salt("folders_scroll"), |ui| {
            if self.config.view.mode != ViewMode::Grid
                && widgets::section_header(ui, "NAVIGATOR", true, None).open
            {
                let texture = self
                    .session
                    .selection
                    .active()
                    .and_then(|id| ui::compare::texture(&self.textures, id));
                ui::inspector::navigator(ui, texture, &mut self.loupe, self.loupe_rect);
                if self.config.view.mode == ViewMode::Compare {
                    self.compare.set_viewport(self.loupe);
                }
            }
            let (folders_open, [refresh, open]) = widgets::section_header_with_actions(
                ui,
                "FOLDERS",
                [
                    widgets::HeaderAction {
                        icon: icons::draw_refresh,
                        label: "Refresh folders and drives",
                    },
                    widgets::HeaderAction {
                        icon: icons::draw_plus,
                        label: "Open folder",
                    },
                ],
            );
            if refresh {
                self.folders.refresh();
            }
            if (refresh || folders_open) && self.folders.request_drives(refresh) {
                self.send(Command::ListDrives);
            }
            if open {
                self.open_dialog(ui.ctx());
            }
            if folders_open {
                self.open_folder_rows(ui);
            }
            ui.separator();
            let query = &mut self.session.query;
            let modified = query.filter != Filter::default() || !query.search.is_empty();
            let reset = modified.then_some(widgets::HeaderAction {
                icon: icons::draw_clear,
                label: "Clear filters and search",
            });
            let filters = widgets::section_header(ui, "FILTERS", true, reset);
            if filters.action {
                query.filter = Filter::default();
                query.search.clear();
            }
            let changed = filters.open && ui::filters::show(ui, query, &self.session.rating_counts);
            if filters.action || changed {
                self.session.mark_dirty();
            }
        });
    }

    fn open_folder_rows(&mut self, ui: &mut Ui) {
        let actions = self
            .folders
            .show(ui, &mut self.config.files, self.session.root.as_deref());
        for path in actions.list {
            self.send(Command::ListSubfolders { path });
        }
        if let Some(path) = actions.explorer {
            self.spawn_helper("cullr-explorer", move || {
                let _ = std::process::Command::new("explorer.exe").arg(path).spawn();
            });
        }
        if let Some(folder) = actions.open {
            self.open(Open {
                folder,
                select: None,
            });
        } else if actions.rescan
            && let Some(request) = self.folder_to_reload()
        {
            self.open(request);
        }
    }
}
