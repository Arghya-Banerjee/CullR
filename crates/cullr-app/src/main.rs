//! Cullr startup, CLI and logging.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{fs, io, path::PathBuf, sync::Arc, time::Instant};

use cullr_core::ConfigStore;
use cullr_engine::{Command, EngineConfig};
use parking_lot::Mutex;
use tracing_subscriber::EnvFilter;

mod app;
mod bootstrap;
mod bridge;
mod icon;
mod icons;
mod input;
mod paths;
mod persist;
mod state;
mod textures;
mod theme;
mod ui;

fn main() -> anyhow::Result<()> {
    let started = Instant::now();
    let (folder, filter) = args()?;
    let paths = paths::Paths::find()?;
    logging(&paths, filter.as_deref());

    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        tracing::error!("{panic}");
        previous_hook(panic);
    }));

    let store = ConfigStore::new(paths.config.clone());
    let config = match store.load() {
        Ok(loaded) => {
            if let Some(warning) = loaded.warning {
                tracing::warn!("{warning}");
            }
            loaded.config
        }
        Err(error) => {
            tracing::warn!(%error, "unable to load settings");
            cullr_core::Config::default()
        }
    };
    let folder = folder.or_else(|| {
        (config.files.restore_last_folder && !config.files.last_folder.as_os_str().is_empty())
            .then(|| config.files.last_folder.clone())
    });
    let repaint = Arc::new(Mutex::new(None::<egui::Context>));
    let notify = repaint.clone();
    let (engine, events) = cullr_engine::start(
        EngineConfig {
            ram_budget_bytes: u64::from(config.cache.max_ram_mb) * 1024 * 1024,
            disk_cache: config
                .cache
                .enable_disk_thumb_cache
                .then_some(paths.database),
            prefetch_ahead: u8::try_from(config.cache.prefetch_ahead).unwrap_or(u8::MAX),
            prefetch_behind: u8::try_from(config.cache.prefetch_behind).unwrap_or(u8::MAX),
            ..EngineConfig::default()
        },
        Arc::new(move || {
            if let Some(ctx) = notify.lock().as_ref() {
                ctx.request_repaint();
            }
        }),
    );
    if let Some(path) = &folder {
        engine.send(Command::OpenFolder {
            path: path.clone(),
            include_subfolders: config.files.include_subfolders,
            group_raw_jpeg: config.files.group_raw_jpeg,
        });
    }
    let icon = icon::load();
    let title_icon = icon.as_ref().map(|icon| {
        egui::ColorImage::from_rgba_unmultiplied(
            [icon.width as usize, icon.height as usize],
            &icon.rgba,
        )
    });
    let options = bootstrap::options(&config.window, icon);
    let fonts = bootstrap::read_fonts();
    eframe::run_native(
        "CullR",
        options,
        Box::new(move |cc| {
            *repaint.lock() = Some(cc.egui_ctx.clone());
            bootstrap::apply(&cc.egui_ctx, fonts);
            let mut app = app::CullrApp::new(
                config,
                store,
                engine,
                events,
                folder,
                started,
                &cc.egui_ctx,
            );
            app.title_icon = title_icon.map(|image| {
                cc.egui_ctx
                    .load_texture("title icon", image, egui::TextureOptions::LINEAR)
            });
            Ok(Box::new(app))
        }),
    )
    .map_err(|error| anyhow::anyhow!("{error}"))
}

fn args() -> anyhow::Result<(Option<PathBuf>, Option<String>)> {
    let (mut folder, mut filter) = (None, None);
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--log" {
            let value = args
                .next()
                .and_then(|value| value.into_string().ok())
                .ok_or_else(|| anyhow::anyhow!("--log requires a UTF-8 filter"))?;
            filter = Some(value);
        } else if arg.to_string_lossy().starts_with('-') || folder.is_some() {
            anyhow::bail!("usage: cullr [FOLDER] [--log FILTER]");
        } else {
            folder = Some(PathBuf::from(arg));
        }
    }
    Ok((folder, filter))
}

fn logging(paths: &paths::Paths, override_filter: Option<&str>) {
    let filter = EnvFilter::builder()
        .with_env_var("CULLR_LOG")
        .with_default_directive(tracing::level_filters::LevelFilter::INFO.into());
    let filter = override_filter.map_or_else(
        || filter.from_env_lossy(),
        |value| filter.parse_lossy(value),
    );
    let builder = tracing_subscriber::fmt().with_env_filter(filter);
    if !cfg!(debug_assertions) {
        let log = &paths.log;
        let open = || {
            fs::create_dir_all(log.parent().unwrap_or_else(|| std::path::Path::new(".")))?;
            let truncate = fs::metadata(log).is_ok_and(|metadata| metadata.len() > 5 * 1024 * 1024);
            fs::OpenOptions::new()
                .create(true)
                .write(true)
                .append(!truncate)
                .truncate(truncate)
                .open(log)
        };
        if let Ok(file) = open() {
            builder
                .with_ansi(false)
                .with_writer(std::sync::Mutex::new(file))
                .init();
            return;
        }
    }
    builder.with_writer(io::stderr).init();
}
