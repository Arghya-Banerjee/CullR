//! Persisted preferences and atomic configuration storage.

use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::catalog::path_key;
use crate::{ColorLabel, FormatClass, PickStatus, SortKey, ViewMode};

/// Persisted ui settings.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct UiConfig {
    /// Left rail width in logical pixels.
    pub left_rail_width: u16,
    /// Right rail width in logical pixels.
    pub right_rail_width: u16,
    /// Filmstrip height in logical pixels.
    pub filmstrip_height: u16,
    /// Grid thumbnail size.
    pub grid_thumb_size: u16,
    /// Filmstrip thumbnail size.
    pub filmstrip_thumb_size: u16,
    /// Advance after single-photo culling edits.
    pub auto_advance: bool,
    /// Opacity of rejected thumbnails.
    pub dim_rejected_opacity: f32,
    /// Hide the left rail.
    pub left_rail_collapsed: bool,
    /// Hide the right rail.
    pub right_rail_collapsed: bool,
    /// Hide the filmstrip.
    pub filmstrip_collapsed: bool,
    /// Hide the filmstrip in focus mode.
    pub focus_hides_filmstrip: bool,
    /// Show the EXIF overlay.
    pub show_exif_overlay: bool,
    /// Normalized Compare divider position.
    pub compare_split: f32,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            left_rail_width: 230,
            right_rail_width: 275,
            filmstrip_height: 108,
            grid_thumb_size: 180,
            filmstrip_thumb_size: 92,
            auto_advance: false,
            dim_rejected_opacity: 0.55,
            left_rail_collapsed: false,
            right_rail_collapsed: false,
            filmstrip_collapsed: false,
            focus_hides_filmstrip: true,
            show_exif_overlay: false,
            compare_split: 0.5,
        }
    }
}

/// Persisted cache settings.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct CacheConfig {
    /// Decoded image memory budget in MiB.
    pub max_ram_mb: u32,
    /// Number of following photos to prefetch.
    pub prefetch_ahead: usize,
    /// Number of preceding photos to prefetch.
    pub prefetch_behind: usize,
    /// Use the SQLite thumbnail cache.
    pub enable_disk_thumb_cache: bool,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            max_ram_mb: 1536,
            prefetch_ahead: 3,
            prefetch_behind: 2,
            enable_disk_thumb_cache: true,
        }
    }
}

/// Persisted files settings.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct FilesConfig {
    /// Group matching RAW and JPEG sources.
    pub group_raw_jpeg: bool,
    /// Include nested photos.
    pub include_subfolders: bool,
    /// Most recently opened folders, newest first.
    pub recent_folders: Vec<PathBuf>,
    /// Explicitly pinned folders.
    pub pinned_folders: Vec<PathBuf>,
    /// Open the previous folder at startup.
    pub restore_last_folder: bool,
    /// Previous folder, empty when unavailable.
    pub last_folder: PathBuf,
    /// Recently used keywords.
    pub recent_keywords: Vec<String>,
}

impl Default for FilesConfig {
    fn default() -> Self {
        Self {
            group_raw_jpeg: true,
            include_subfolders: false,
            recent_folders: Vec::new(),
            pinned_folders: Vec::new(),
            restore_last_folder: true,
            last_folder: PathBuf::new(),
            recent_keywords: Vec::new(),
        }
    }
}

/// Persisted window settings.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct WindowConfig {
    /// Horizontal position.
    pub x: i32,
    /// Vertical position.
    pub y: i32,
    /// Window width.
    pub width: u16,
    /// Window height.
    pub height: u16,
    /// Start maximized.
    pub maximized: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            width: 1280,
            height: 800,
            maximized: false,
        }
    }
}

/// Persisted view settings.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct ViewConfig {
    /// Active view.
    pub mode: ViewMode,
    /// Primary sort key.
    pub sort_key: SortKey,
    /// Reverse the primary sort order.
    pub sort_descending: bool,
    /// Accepted pick statuses.
    pub filter_flags: Vec<PickStatus>,
    /// Rating operation or empty.
    pub filter_rating_op: String,
    /// Rating to compare against.
    pub filter_rating: u8,
    /// Accepted colors.
    pub filter_labels: Vec<ColorLabel>,
    /// Accepted format classes.
    pub filter_formats: Vec<FormatClass>,
}

impl Default for ViewConfig {
    fn default() -> Self {
        Self {
            mode: ViewMode::Grid,
            sort_key: SortKey::CaptureTime,
            sort_descending: false,
            filter_flags: Vec::new(),
            filter_rating_op: String::new(),
            filter_rating: 0,
            filter_labels: Vec::new(),
            filter_formats: Vec::new(),
        }
    }
}

/// Cullr's persisted settings.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct Config {
    /// Workspace and panels.
    pub ui: UiConfig,
    /// Prefetch and cache limits.
    pub cache: CacheConfig,
    /// Folder behavior and history.
    pub files: FilesConfig,
    /// Window geometry.
    pub window: WindowConfig,
    /// Mode, sorting and filters.
    pub view: ViewConfig,
    /// Action-name to chord overrides.
    pub keymap: toml::Table,
}

impl Config {
    /// Returns settings clamped to supported ranges.
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        self.ui.left_rail_width = self.ui.left_rail_width.clamp(160, 380);
        self.ui.right_rail_width = self.ui.right_rail_width.clamp(220, 420);
        self.ui.filmstrip_height = self.ui.filmstrip_height.clamp(76, 240);
        self.ui.grid_thumb_size = self.ui.grid_thumb_size.clamp(80, 400);
        self.ui.filmstrip_thumb_size = self
            .ui
            .filmstrip_thumb_size
            .clamp(48, self.ui.filmstrip_height - 16);
        self.ui.dim_rejected_opacity = bounded(self.ui.dim_rejected_opacity, 0.55);
        self.ui.compare_split = bounded(self.ui.compare_split, 0.5);
        self.cache.max_ram_mb = self.cache.max_ram_mb.clamp(512, 8192);
        self.view.filter_rating = self.view.filter_rating.min(5);
        if !matches!(
            self.view.filter_rating_op.as_str(),
            "at_least" | "exactly" | "at_most"
        ) {
            self.view.filter_rating_op.clear();
        }
        self.window.width = self.window.width.max(1);
        self.window.height = self.window.height.max(1);
        self.files.trim_recent();
        self
    }
}

fn bounded(value: f32, default: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        default
    }
}

impl FilesConfig {
    /// Promotes a folder to the top of the recent list.
    pub fn remember_folder(&mut self, path: &Path) {
        self.last_folder = path.to_owned();
        self.recent_folders.insert(0, path.to_owned());
        self.trim_recent();
    }

    fn trim_recent(&mut self) {
        let mut seen = HashSet::new();
        self.recent_folders
            .retain(|path| !path.as_os_str().is_empty() && seen.insert(path_key(path)));
        self.recent_folders.truncate(15);
    }
}

/// I/O or encoding failure in the config store.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The filesystem operation failed.
    #[error("configuration i/o at {path}: {source}")]
    Io {
        /// Path reported to the user.
        path: PathBuf,
        /// Underlying operating system error.
        source: io::Error,
    },
    /// The current config could not be encoded.
    #[error("could not encode configuration: {0}")]
    Serialize(#[from] toml::ser::Error),
}

/// Config plus a recoverable warning from schema parsing.
#[derive(Debug)]
pub struct ConfigLoad {
    /// Settings to use.
    pub config: Config,
    /// Parse or backup error for logging.
    pub warning: Option<String>,
}

/// A config file at a caller-selected location.
#[derive(Clone, Debug)]
pub struct ConfigStore {
    path: PathBuf,
}

impl ConfigStore {
    /// Points the store at a TOML file.
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Loads settings, recovering to defaults on a missing or malformed file.
    pub fn load(&self) -> Result<ConfigLoad, ConfigError> {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(ConfigLoad {
                    config: Config::default(),
                    warning: None,
                });
            }
            Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                return Ok(self.recover(&error.to_string()));
            }
            Err(error) => return Err(self.io(error)),
        };
        match toml::from_str::<Config>(&text) {
            Ok(config) => Ok(ConfigLoad {
                config: config.sanitized(),
                warning: None,
            }),
            Err(error) => Ok(self.recover(&error.to_string())),
        }
    }

    /// Flushes a temporary file and atomically replaces the config.
    pub fn save(&self, config: &Config) -> Result<(), ConfigError> {
        if let Some(parent) = self
            .path
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
        {
            fs::create_dir_all(parent).map_err(|source| self.io(source))?;
        }
        let bytes = toml::to_string_pretty(config)?;
        let temp = alternate(&self.path, ".tmp");
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|source| self.io(source))?;
        let written = file
            .write_all(bytes.as_bytes())
            .and_then(|()| file.sync_all());
        drop(file);
        let result = written.and_then(|()| fs::rename(&temp, &self.path));
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result.map_err(|source| self.io(source))
    }

    fn recover(&self, detail: &str) -> ConfigLoad {
        let backup = alternate(&self.path, ".bak");
        let warning = match fs::rename(&self.path, &backup) {
            Ok(()) => format!(
                "invalid configuration, moved to {}: {detail}",
                backup.display()
            ),
            Err(error) => {
                format!("invalid configuration: {detail}; could not create backup: {error}")
            }
        };
        ConfigLoad {
            config: Config::default(),
            warning: Some(warning),
        }
    }

    fn io(&self, source: io::Error) -> ConfigError {
        ConfigError::Io {
            path: self.path.clone(),
            source,
        }
    }
}

fn alternate(path: &Path, suffix: &str) -> PathBuf {
    let mut alternate = path.as_os_str().to_owned();
    alternate.push(suffix);
    alternate.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_sanitize_and_load_partial_settings() {
        assert_eq!(Config::default().sanitized(), Config::default());
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        fs::write(&path, "[ui]\nleft_rail_width = 110\nunknown = 10\n").unwrap();
        let store = ConfigStore::new(path);
        let config = store.load().unwrap().config;
        assert_eq!(config.ui.left_rail_width, 160);
        assert_eq!(config.cache.max_ram_mb, 1536);
        store.save(&config).unwrap();
        assert_eq!(store.load().unwrap().config, config);
    }

    #[test]
    fn recent_folders_are_case_insensitive_and_bounded() {
        let mut settings = FilesConfig::default();
        for index in 0..20 {
            settings.remember_folder(Path::new(&format!("shoot-{index}")));
        }
        settings.remember_folder(Path::new("SHOOT-18"));
        assert_eq!(settings.recent_folders.len(), 15);
        assert_eq!(settings.recent_folders[0], Path::new("SHOOT-18"));
    }
}
