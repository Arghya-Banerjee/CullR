//! Main-thread frame orchestration for the culling workspace.

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use crossbeam_channel::{Receiver, Sender, unbounded};
use cullr_core::{Action, Config, ConfigStore, ImageId, Keymap, Product, ViewMode};
use cullr_engine::{Command, EngineHandle, Event, Stats};
use egui::{
    Align2, CentralPanel, Context, Frame, Margin, Rect, SidePanel, Stroke, TopBottomPanel, pos2,
    vec2,
};

use crate::{
    bridge::Bridge,
    input,
    persist::Persistence,
    state::{layout, session::Session, viewport::Viewport},
    textures::Textures,
    theme,
    ui::{self, folders::Folders, workspace},
};

mod actions;
mod events;
mod exit;
mod pro;

struct Open {
    folder: PathBuf,
    select: Option<PathBuf>,
}

pub(crate) struct CullrApp {
    pub(crate) title_icon: Option<egui::TextureHandle>,
    config: Config,
    persisted: Config,
    persistence: Persistence,
    engine: Option<EngineHandle>,
    events: Receiver<Event>,
    session: Session,
    bridge: Bridge,
    folders: Folders,
    textures: Textures,
    layout: layout::Layout,
    loupe: Viewport,
    compare: ui::compare::Compare,
    metadata: ui::metadata::MetadataEditor,
    histogram: HashMap<ImageId, Arc<cullr_decode::Histogram>>,
    shortcut_help: bool,
    delete_dialog: Option<ui::dialogs::DeleteDialog>,
    exit: exit::Exit,
    loupe_rect: Rect,
    keys: Keymap,
    search_focus: bool,
    helpers: Vec<std::thread::JoinHandle<()>>,
    open_sender: Sender<Open>,
    open_receiver: Receiver<Open>,
    requested: Option<PathBuf>,
    select_after_open: Option<PathBuf>,
    banner: Option<String>,
    codec_notice: bool,
    read_only: bool,
    xmp_pending: usize,
    local_edits: HashSet<cullr_core::SidecarId>,
    stats: Stats,
    perf: bool,
    drained: usize,
    started: Instant,
    first_frame: bool,
    painted_folder: bool,
    frame_ms: f64,
    frame_peak_ms: f64,
    peak_since: Instant,
    first_frame_ms: u128,
    folder_ms: Option<u128>,
    advance_started: Option<(ImageId, Instant)>,
    advance_ms: Option<f64>,
}

impl CullrApp {
    pub(crate) fn new(
        config: Config,
        store: ConfigStore,
        engine: EngineHandle,
        events: Receiver<Event>,
        requested: Option<PathBuf>,
        started: Instant,
        ctx: &Context,
    ) -> Self {
        let (open_sender, open_receiver) = unbounded();
        let session = Session::new(&config);
        let (keys, warnings) = Keymap::from_overrides(&config.keymap);
        for warning in &warnings {
            tracing::warn!("{warning}");
        }
        let banner = (!warnings.is_empty()).then(|| {
            format!(
                "{} shortcut entries need attention. See the log.",
                warnings.len()
            )
        });
        Self {
            title_icon: None,
            keys,
            persisted: config.clone(),
            config,
            persistence: Persistence::new(store),
            engine: Some(engine),
            events,
            session,
            bridge: Bridge::default(),
            folders: Folders::default(),
            textures: Textures::new(ctx),
            layout: layout::Layout::default(),
            loupe: Viewport::default(),
            loupe_rect: Rect::NOTHING,
            search_focus: false,
            helpers: Vec::new(),
            open_sender,
            open_receiver,
            requested,
            select_after_open: None,
            banner,
            codec_notice: false,
            read_only: false,
            xmp_pending: 0,
            compare: ui::compare::Compare::default(),
            metadata: ui::metadata::MetadataEditor::default(),
            histogram: HashMap::new(),
            shortcut_help: false,
            delete_dialog: None,
            exit: exit::Exit::default(),
            local_edits: HashSet::new(),
            stats: Stats::default(),
            perf: false,
            drained: 0,
            started,
            first_frame: true,
            painted_folder: false,
            frame_ms: 0.0,
            frame_peak_ms: 0.0,
            peak_since: started,
            first_frame_ms: 0,
            folder_ms: None,
            advance_started: None,
            advance_ms: None,
        }
    }

    fn send(&self, command: Command) {
        if let Some(engine) = &self.engine {
            engine.send(command);
        }
    }

    fn frame(&mut self, ctx: &Context) {
        let frame_start = Instant::now();
        if std::mem::take(&mut self.first_frame) {
            self.first_frame_ms = self.started.elapsed().as_millis();
            tracing::info!("startup: first frame in {} ms", self.first_frame_ms);
        }
        self.reap_helpers();
        self.receive(ctx);
        if self.exit.frame(ctx, &mut self.engine) {
            return;
        }
        self.handle_drops(ctx);
        for (action, extend) in input::actions(ctx, &self.keys) {
            if self.shortcut_help {
                if matches!(action, Action::Escape | Action::ShowShortcutHelp) {
                    self.shortcut_help = false;
                }
            } else if self.delete_dialog.is_none() {
                self.action(ctx, action, extend);
            }
        }
        self.session.rebuild();
        if self.config.view.mode == ViewMode::Compare {
            self.compare.reconcile(&self.session.view);
            self.sync_compare_focus();
        }
        let active = self.session.selection.active();
        let keep_visible = active != self.layout.last_active_scroll;
        self.layout.last_active_scroll = active;
        if keep_visible && self.config.view.mode != ViewMode::Grid {
            self.advance_started = active.map(|id| (id, frame_start));
        }
        let pinned: HashSet<_> = active
            .into_iter()
            .flat_map(|id| {
                let index = self
                    .session
                    .view
                    .iter()
                    .position(|&item| item == id)
                    .unwrap_or(0);
                self.session
                    .view
                    .get(index.saturating_sub(1)..(index + 2).min(self.session.view.len()))
                    .unwrap_or_default()
                    .iter()
                    .copied()
            })
            .collect();
        self.textures.begin_frame(ctx, &pinned);

        let chrome = ui::chrome::title(
            ctx,
            self.title_icon.as_ref(),
            self.config.view.mode,
            &mut self.session.query.search,
            std::mem::take(&mut self.search_focus),
        );
        if chrome.open {
            self.open_dialog(ctx);
        }
        self.set_mode(chrome.mode);
        if chrome.search_changed {
            self.session.mark_dirty();
            self.session.rebuild();
        }

        TopBottomPanel::bottom("status")
            .exact_height(layout::STATUS_HEIGHT)
            .frame(
                Frame::NONE
                    .fill(theme::CHROME)
                    .inner_margin(Margin::symmetric(8, 0)),
            )
            .show(ctx, |ui| {
                let rect = ui.max_rect().expand2(vec2(8.0, 0.0));
                ui.painter().line_segment(
                    [rect.left_top(), rect.right_top()],
                    Stroke::new(1.0_f32, theme::HAIRLINE),
                );
                workspace::photo_status(ui, &self.session, self.xmp_pending, self.read_only);
            });
        let mut visible = Vec::new();
        let mut overscan = Vec::new();
        let mut thumb_size: f32 = 48.0;
        if !self.config.ui.filmstrip_collapsed
            && !(self.layout.focus && self.config.ui.focus_hides_filmstrip)
        {
            let size = self.config.ui.filmstrip_height;
            TopBottomPanel::bottom("filmstrip")
                .exact_height(f32::from(size))
                .frame(Frame::NONE.fill(theme::CHROME))
                .show(ctx, |ui| {
                    let body = ui.max_rect();
                    ui::chrome::splitter(
                        ui,
                        Rect::from_min_max(body.min, pos2(body.right(), body.top() + 5.0)),
                        &mut self.config.ui.filmstrip_height,
                        ui::chrome::SplitEdge::Filmstrip,
                    );
                    let controls = Rect::from_min_max(
                        pos2(body.right() - 172.0, body.top() + 6.0),
                        body.right_bottom(),
                    );
                    let tray = Rect::from_min_max(
                        body.min + vec2(6.0, 6.0),
                        pos2(controls.left() - 6.0, body.bottom() - 4.0),
                    );
                    let maximum = size.saturating_sub(26).max(48);
                    let size = f32::from(self.config.ui.filmstrip_thumb_size.min(maximum));
                    let compare = self.config.view.mode == ViewMode::Compare;
                    let markers = compare.then(|| self.compare.pair()).flatten();
                    let before = self.session.selection.active();
                    let shown = ui
                        .scope_builder(egui::UiBuilder::new().max_rect(tray), |ui| {
                            ui.set_clip_rect(ui.clip_rect().intersect(tray));
                            ui::photo::filmstrip(
                                ui,
                                &mut self.session,
                                &self.textures,
                                size,
                                self.config.ui.dim_rejected_opacity,
                                keep_visible,
                                markers,
                            )
                        })
                        .inner;
                    ui.painter().line_segment(
                        [controls.left_top(), controls.left_bottom()],
                        Stroke::new(1.0_f32, theme::HAIRLINE),
                    );
                    let settings = controls.shrink2(vec2(9.0, 3.0));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(settings), |ui| {
                        ui.horizontal(|ui| {
                            ui.strong("Thumbnail size");
                            if ui
                                .small_button("▾")
                                .on_hover_text("Collapse filmstrip")
                                .clicked()
                            {
                                self.config.ui.filmstrip_collapsed = true;
                            }
                        });
                        ui.spacing_mut().slider_width = 92.0;
                        ui.add(egui::Slider::new(
                            &mut self.config.ui.filmstrip_thumb_size,
                            48..=maximum,
                        ));
                        let index = self
                            .session
                            .selection
                            .active()
                            .and_then(|id| self.session.view.iter().position(|&item| item == id))
                            .map_or(0, |index| index + 1);
                        ui.small(format!("{index} / {}", self.session.view.len()));
                    });
                    let after = self.session.selection.active();
                    if compare
                        && before != after
                        && let Some(id) = after
                    {
                        self.compare.choose_candidate(id);
                    }
                    visible.extend(shown.visible);
                    overscan.extend(shown.overscan);
                    thumb_size = thumb_size.max(size);
                    if shown.open {
                        self.set_mode(ViewMode::Loupe);
                    }
                });
        } else if self.config.ui.filmstrip_collapsed && !self.layout.focus {
            TopBottomPanel::bottom("filmstrip_toggle")
                .exact_height(20.0)
                .frame(workspace::background(theme::CHROME))
                .show(ctx, |ui| {
                    if ui.small_button("▴ Filmstrip").clicked() {
                        self.config.ui.filmstrip_collapsed = false;
                    }
                });
        }

        self.rails(ctx);
        CentralPanel::default()
            .frame(workspace::background(theme::MATTE).inner_margin(Margin {
                bottom: 0,
                ..Margin::same(8)
            }))
            .show(ctx, |ui| {
                if let Some(message) = &self.banner
                    && workspace::banner(ui, message)
                {
                    self.banner = None;
                }
                let spacing = ui.spacing();
                let mut controls_height = layout::TOOLBAR_HEIGHT + spacing.item_spacing.y;
                if self.config.view.mode != ViewMode::Grid {
                    controls_height += spacing.interact_size.y + spacing.item_spacing.y;
                }
                let height = (ui.available_height() - controls_height).max(0.0);
                ui.allocate_ui(vec2(ui.available_width(), height), |ui| {
                    ui.set_min_height(height);
                    ui.set_max_height(height);
                    match self.config.view.mode {
                        ViewMode::Grid => {
                            let size = f32::from(self.config.ui.grid_thumb_size);
                            let shown = ui::photo::grid(
                                ui,
                                &mut self.session,
                                &self.textures,
                                size,
                                self.config.ui.dim_rejected_opacity,
                                keep_visible,
                            );
                            self.layout.columns = shown.columns;
                            thumb_size = thumb_size.max(size);
                            visible.extend(shown.visible);
                            overscan.extend(shown.overscan);
                            if shown.open {
                                self.set_mode(ViewMode::Loupe);
                            }
                        }
                        ViewMode::Loupe => {
                            let active = self.session.selection.active();
                            let texture = active.and_then(|id| {
                                self.textures
                                    .get(id, Product::Full)
                                    .or_else(|| self.textures.get(id, Product::Display(0)))
                                    .or_else(|| self.textures.thumb(id))
                            });
                            let fallback = active
                                .and_then(|id| self.session.catalog.entry(id))
                                .and_then(|entry| entry.decode_failed.as_deref())
                                .unwrap_or(if self.session.root.is_none() {
                                    "Open a folder to start culling"
                                } else {
                                    ""
                                });
                            self.loupe_rect =
                                workspace::loupe(ui, &mut self.loupe, texture, fallback, true);
                            if self.config.ui.show_exif_overlay
                                && let Some(id) = active
                            {
                                ui::inspector::overlay(
                                    ui.painter(),
                                    self.loupe_rect,
                                    &self.session,
                                    id,
                                );
                            }
                        }
                        ViewMode::Compare => {
                            self.loupe_rect = self.compare.show(
                                ui,
                                &self.session,
                                &self.textures,
                                &mut self.config.ui.compare_split,
                                self.config.ui.show_exif_overlay,
                            );
                            self.loupe = self.compare.viewport();
                            self.sync_compare_focus();
                        }
                    }
                });
                let active = self
                    .session
                    .selection
                    .active()
                    .and_then(|id| self.session.catalog.metadata(id));
                let percent = self.display_texture().map(|texture| {
                    self.loupe.scale(
                        self.loupe_rect,
                        vec2(texture.dimensions.0 as f32, texture.dimensions.1 as f32),
                        ctx.pixels_per_point(),
                    ) * ctx.pixels_per_point()
                        * 100.0
                });
                let action = Frame::NONE
                    .fill(theme::CHROME)
                    .inner_margin(Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        egui::ScrollArea::horizontal()
                            .id_salt("culling_controls")
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                workspace::toolbar(
                                    ui,
                                    self.session.selection.selected().len(),
                                    active,
                                    &mut self.config.ui.auto_advance,
                                )
                            })
                            .inner
                    })
                    .inner;
                if let Some(action) = action {
                    self.action(ctx, action, false);
                }
                if self.config.view.mode != ViewMode::Grid {
                    egui::ScrollArea::horizontal()
                        .id_salt("zoom_controls")
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if self.config.view.mode == ViewMode::Compare {
                                    ui.checkbox(
                                        &mut self.compare.synchronized,
                                        "Sync compare zoom",
                                    );
                                    ui.separator();
                                }
                                workspace::zoom_buttons(ui, &mut self.loupe);
                                if let Some(percent) = percent {
                                    ui.small(format!("{percent:.0}%"));
                                }
                            });
                        });
                    if self.config.view.mode == ViewMode::Compare {
                        self.compare.set_viewport(self.loupe);
                    }
                }
            });
        if !self.painted_folder && !self.session.view.is_empty() {
            self.painted_folder = true;
            let elapsed = self.started.elapsed().as_millis();
            self.folder_ms = Some(elapsed);
            tracing::info!("startup: folder restored in {elapsed} ms");
        }
        if let Some((id, since)) = self.advance_started
            && self.session.selection.active() == Some(id)
            && self.display_texture().is_some()
        {
            self.advance_ms = Some(since.elapsed().as_secs_f64() * 1000.0);
            self.advance_started = None;
        }
        self.request_products(ctx, visible, overscan, thumb_size);
        if self.perf {
            self.performance(ctx);
        }
        self.modal_dialogs(ctx);
        ui::chrome::resize_edges(ctx);
        self.persist_frame(ctx);
        self.frame_ms = frame_start.elapsed().as_secs_f64() * 1000.0;
        if self.peak_since.elapsed() >= Duration::from_secs(1) {
            self.peak_since = frame_start;
            self.frame_peak_ms = self.frame_ms;
        } else {
            self.frame_peak_ms = self.frame_peak_ms.max(self.frame_ms);
        }
    }

    fn rails(&mut self, ctx: &Context) {
        if self.layout.focus {
            return;
        }
        if self.config.ui.left_rail_collapsed {
            SidePanel::left("folders_collapsed")
                .exact_width(20.0)
                .show(ctx, |ui| {
                    if ui.small_button("▸").clicked() {
                        self.config.ui.left_rail_collapsed = false;
                    }
                });
        } else {
            let width = f32::from(self.config.ui.left_rail_width);
            SidePanel::left("left_rail")
                .exact_width(width)
                .resizable(false)
                .frame(
                    Frame::NONE.fill(theme::PANEL).inner_margin(Margin {
                        right: 0,
                        ..Margin::symmetric(8, 4)
                    }),
                )
                .show(ctx, |ui| {
                    let rect = ui.max_rect();
                    let grip = Rect::from_min_max(
                        pos2(rect.right() - 10.0, rect.top()),
                        rect.right_bottom(),
                    );
                    // Keep the scrolling folder controls clear of the resize target.
                    let content = Rect::from_min_max(rect.min, grip.left_bottom());
                    ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
                        ui.set_clip_rect(ui.clip_rect().intersect(content));
                        self.folders_panel(ui);
                    });
                    ui::chrome::splitter(
                        ui,
                        grip,
                        &mut self.config.ui.left_rail_width,
                        ui::chrome::SplitEdge::LeftRail,
                    );
                });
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
            SidePanel::right("right_rail")
                .exact_width(width)
                .resizable(false)
                .show(ctx, |ui| {
                    if ui
                        .small_button("▸")
                        .on_hover_text("Collapse right rail")
                        .clicked()
                    {
                        self.config.ui.right_rail_collapsed = true;
                    }
                    egui::ScrollArea::vertical()
                        .id_salt("info_scroll")
                        .show(ui, |ui| {
                            let active = self.session.selection.active();
                            egui::CollapsingHeader::new("HISTOGRAM")
                                .id_salt("Histogram")
                                .default_open(true)
                                .show(ui, |ui| {
                                    let data = active
                                        .and_then(|id| self.histogram.get(&id))
                                        .map(Arc::as_ref);
                                    let exif = active
                                        .and_then(|id| self.session.catalog.entry(id))
                                        .and_then(|entry| entry.exif.as_ref());
                                    ui::inspector::histogram(ui, data, exif);
                                });
                            ui.separator();
                            egui::CollapsingHeader::new("FILE & CAMERA")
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
                            pos2(rect.left() - 2.0, rect.top()),
                            pos2(rect.left() + 3.0, rect.bottom()),
                        ),
                        &mut self.config.ui.right_rail_width,
                        ui::chrome::SplitEdge::RightRail,
                    );
                });
        }
    }

    fn folders_panel(&mut self, ui: &mut egui::Ui) {
        if ui
            .small_button("◂")
            .on_hover_text("Collapse left rail")
            .clicked()
        {
            self.config.ui.left_rail_collapsed = true;
        }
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
                egui::CollapsingHeader::new("FOLDERS")
                    .id_salt("Folders")
                    .default_open(true)
                    .show(ui, |ui| {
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
                egui::CollapsingHeader::new("FILTERS")
                    .id_salt("Filters")
                    .default_open(true)
                    .show(ui, |ui| {
                        if ui::filters::show(ui, &mut self.session.query) {
                            self.session.mark_dirty();
                        }
                        if self.config.view.mode == ViewMode::Grid {
                            ui.separator();
                            ui.strong("Grid size");
                            ui.scope(|ui| {
                                ui.spacing_mut().slider_width =
                                    (ui.available_width() - 42.0).max(32.0);
                                ui.add(
                                    egui::Slider::new(&mut self.config.ui.grid_thumb_size, 80..=400)
                                        .step_by(20.0),
                                );
                            });
                        }
                    });
            });
    }
}

impl CullrApp {
    fn performance(&self, ctx: &Context) {
        egui::Window::new("Performance")
            .anchor(Align2::RIGHT_TOP, [-10.0, 48.0])
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.monospace(format!(
                    "Frame {:.1} ms   Peak {:.1} ms   Events {}",
                    self.frame_ms, self.frame_peak_ms, self.drained
                ));
                ui.monospace(format!("Startup {} ms", self.first_frame_ms));
                if let Some(folder) = self.folder_ms {
                    ui.monospace(format!("Folder {folder} ms"));
                }
                if let Some(latency) = self.advance_ms {
                    ui.monospace(format!("Loupe advance {latency:.1} ms"));
                }
                ui.monospace(format!(
                    "GPU {:.1} / 512 MiB",
                    self.textures.bytes as f64 / 1_048_576.0
                ));
                ui.monospace(format!(
                    "Uploads {:.1} MiB",
                    self.textures.uploaded as f64 / 1_048_576.0
                ));
                let total = self.stats.hits + self.stats.misses;
                let hit_rate = self.stats.hits as f64 / total.max(1) as f64 * 100.0;
                ui.monospace(format!(
                    "RAM {:.1} MiB   Hits {hit_rate:.0}%",
                    self.stats.bytes as f64 / 1_048_576.0
                ));
                ui.monospace(format!("Queues {:?}", self.stats.queued));
            });
    }
}

impl eframe::App for CullrApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.frame(ctx);
    }

    fn on_exit(&mut self) {
        self.persistence.finish(&self.config);
        for thread in self.helpers.drain(..) {
            let _ = thread.join();
        }
        if let Some(engine) = self.engine.take() {
            let report = engine.shutdown(Duration::from_secs(3));
            for path in report.unwritten {
                tracing::error!(path = %path.display(), "unsaved sidecar on exit");
            }
        }
    }
}
