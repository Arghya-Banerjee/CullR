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
use egui::{Align2, CentralPanel, Context, Frame, Rect, TopBottomPanel, pos2, vec2};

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
mod opening;
mod pro;
mod shell;

use opening::{Open, Opening};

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
    compare_from_survey: bool,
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
    opening: Opening,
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
    folder_preview_since: Option<Instant>,
    advance_ms: Option<f64>,
}

impl CullrApp {
    pub(crate) fn new(
        mut config: Config,
        store: ConfigStore,
        engine: EngineHandle,
        events: Receiver<Event>,
        requested: Option<PathBuf>,
        started: Instant,
        ctx: &Context,
    ) -> Self {
        let (open_sender, open_receiver) = unbounded();
        if config.view.mode == ViewMode::Survey {
            config.view.mode = ViewMode::Grid;
        }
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
            opening: Opening::new(requested),
            select_after_open: None,
            banner,
            codec_notice: false,
            read_only: false,
            xmp_pending: 0,
            compare: ui::compare::Compare::default(),
            compare_from_survey: false,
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
            folder_preview_since: None,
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
            self.reconcile_compare();
        }
        let active = self.session.active(self.config.view.mode);
        let keep_visible = active != self.layout.last_active_scroll;
        self.layout.last_active_scroll = active;
        if keep_visible && matches!(self.config.view.mode, ViewMode::Loupe | ViewMode::Compare) {
            self.advance_started = active.map(|id| (id, frame_start));
        }
        let mut pinned: HashSet<_> = active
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
        if self.config.view.mode == ViewMode::Survey {
            pinned.extend(active);
            pinned.extend(self.session.survey.reference());
        } else if self.config.view.mode == ViewMode::Compare
            && let Some((select, candidate)) = self.compare.pair()
        {
            pinned.extend([select, candidate]);
        }
        self.textures.begin_frame(ctx, &pinned);

        let window_center_x = ctx.content_rect().center().x;
        let panels = self.layout.visible_panels(&self.config.ui);
        let title = ui::chrome::title(
            ctx,
            window_center_x,
            &mut self.session.query.search,
            std::mem::take(&mut self.search_focus),
            panels,
        );
        if title.search_changed {
            self.session.mark_dirty();
            self.session.rebuild();
        }
        if let Some(panel) = title.panel {
            self.layout.toggle_panel(&mut self.config.ui, panel);
            ctx.request_repaint();
        }
        let panels = self.layout.visible_panels(&self.config.ui);

        self.status_bar(ctx);
        let mut visible = Vec::new();
        let mut overscan = Vec::new();
        let mut thumb_size: f32 = 48.0;
        if panels.filmstrip {
            let size = self.config.ui.filmstrip_height;
            TopBottomPanel::bottom("filmstrip_panel")
                .exact_height(f32::from(size))
                .show_separator_line(false)
                .frame(Frame::NONE.fill(theme::MATTE))
                .show(ctx, |ui| {
                    let body = ui.max_rect();
                    ui::chrome::splitter(
                        ui,
                        Rect::from_min_max(body.min, pos2(body.right(), body.top() + 5.0)),
                        &mut self.config.ui.filmstrip_height,
                        ui::chrome::SplitEdge::Filmstrip,
                    );
                    let maximum = layout::filmstrip_thumb_max(size);
                    let size = f32::from(self.config.ui.filmstrip_thumb_size.min(maximum));
                    let tray =
                        Rect::from_min_max(body.min + vec2(8.0, 6.0), body.max - vec2(8.0, 1.0));
                    let strip_mode = match self.config.view.mode {
                        ViewMode::Compare => ui::photo::StripMode::Compare(self.compare.pair()),
                        ViewMode::Survey => ui::photo::StripMode::Survey,
                        ViewMode::Grid | ViewMode::Loupe => ui::photo::StripMode::Browse,
                    };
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
                                strip_mode,
                            )
                        })
                        .inner;

                    if self.config.view.mode == ViewMode::Compare
                        && let Some(id) = shown.strip_choice
                    {
                        self.compare.choose_candidate(id);
                        self.sync_compare_focus();
                    }
                    visible.extend(shown.visible);
                    overscan.extend(shown.overscan);
                    thumb_size = thumb_size.max(size);
                    if shown.open {
                        self.set_mode(ViewMode::Loupe);
                    }
                });
        }

        if panels.left {
            self.left_sidebar(ctx);
        }
        self.session.rebuild();
        let toolbar = ui::chrome::workspace(
            ctx,
            window_center_x,
            self.config.view.mode,
            self.session.root.as_deref(),
            !panels.left,
            self.title_icon.as_ref(),
        );
        if toolbar.open {
            self.open_dialog(ctx);
        }
        if let Some(folder) = toolbar.folder {
            self.open(Open {
                folder,
                select: None,
            });
        }
        self.set_mode(toolbar.mode);
        if self.config.view.mode == ViewMode::Compare {
            self.reconcile_compare();
        }
        if panels.right {
            self.right_inspector(ctx);
        }
        self.action_toolbar(ctx);
        let mut survey_request = None;
        CentralPanel::default()
            .frame(Frame::NONE.fill(theme::MATTE))
            .show(ctx, |ui| {
                if let Some(message) = &self.banner
                    && workspace::banner(ui, message)
                {
                    self.banner = None;
                }
                let spacing = ui.spacing();
                let mut controls_height = 0.0;
                if matches!(self.config.view.mode, ViewMode::Loupe | ViewMode::Compare) {
                    controls_height = spacing.interact_size.y + spacing.item_spacing.y;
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
                        ViewMode::Survey => {
                            let shown = ui::survey::show(ui, &mut self.session, &self.textures);
                            self.layout.columns = shown.columns;
                            survey_request = Some(shown.request);
                            if shown.compare {
                                self.set_mode(ViewMode::Compare);
                                survey_request = None;
                            }
                        }
                        ViewMode::Loupe => {
                            let active = self.session.active(self.config.view.mode);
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
                let percent = self.display_texture().map(|texture| {
                    self.loupe.scale(
                        self.loupe_rect,
                        vec2(texture.dimensions.0 as f32, texture.dimensions.1 as f32),
                        ctx.pixels_per_point(),
                    ) * ctx.pixels_per_point()
                        * 100.0
                });

                if matches!(self.config.view.mode, ViewMode::Loupe | ViewMode::Compare) {
                    ui::widgets::scroll(
                        ui,
                        egui::ScrollArea::horizontal()
                            .id_salt("zoom_controls")
                            .auto_shrink([false, true]),
                        |ui| {
                            ui.horizontal(|ui| {
                                if self.config.view.mode == ViewMode::Compare {
                                    if self.compare_from_survey
                                        && ui.button("Back to Survey").clicked()
                                    {
                                        self.set_mode(ViewMode::Survey);
                                        ctx.request_repaint();
                                    }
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
                        },
                    );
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
        self.request_products(ctx, visible, overscan, thumb_size, survey_request);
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
