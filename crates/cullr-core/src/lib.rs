//! Domain types and culling rules for the active catalog.
//!
//! Only the config store performs I/O. UI and worker threads live in other crates.

#![forbid(unsafe_code)]

mod action;
mod catalog;
mod config;
pub mod edit;
mod exif;
mod flag;
mod format;
mod history;
mod id;
mod keymap;
mod label;
mod metadata;
mod product;
mod rating;
mod selection;
mod view;

pub use action::Action;
pub use catalog::{Catalog, Entry, NewEntry, SidecarId, SidecarRecord};
pub use config::{
    CacheConfig, Config, ConfigError, ConfigLoad, ConfigStore, FilesConfig, UiConfig, ViewConfig,
    WindowConfig,
};
pub use exif::{CaptureTime, ExifSummary, ExposureTime};
pub use flag::PickStatus;
pub use format::{FileFormat, FormatClass, RawKind};
pub use history::{Direction, Edit, FieldChange, History, SidecarPatchIntent};
pub use id::{ImageId, SessionId};
pub use keymap::{InvalidChord, Key, KeyChord, Keymap};
pub use label::{ColorLabel, Label, toggle_label};
pub use metadata::{FieldValue, LibraryMetadata, MetadataField, deduplicate_keywords};
pub use product::{Product, ThumbBucket};
pub use rating::{InvalidRating, Rating};
pub use selection::{Selection, ViewMode};
pub use view::{
    Filter, FlagSet, FormatSet, LabelSet, RatingOp, SortDirection, SortKey, ViewQuery, build_view,
};
