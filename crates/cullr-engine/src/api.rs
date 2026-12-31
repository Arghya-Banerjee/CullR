//! Public background-engine commands and events.

use std::{path::PathBuf, sync::Arc, time::Duration};

use cullr_core::{ExifSummary, ImageId, NewEntry, SessionId, ThumbBucket};
use cullr_decode::{DecodedImage, Histogram};
use cullr_xmp::{XmpData, XmpPatch};

/// Engine startup settings and limits.
#[derive(Clone, Debug)]
pub struct EngineConfig {
    /// Optional override of the worker count.
    pub workers: Option<usize>,
    /// RAM cache limit in bytes.
    pub ram_budget_bytes: u64,
    /// SQLite thumbnail cache location, if enabled.
    pub disk_cache: Option<PathBuf>,
    /// Prefetch count after the active item.
    pub prefetch_ahead: u8,
    /// Prefetch count before the active item.
    pub prefetch_behind: u8,
    /// Toolkit name written to new sidecars.
    pub toolkit: String,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            workers: None,
            ram_budget_bytes: 1536 * 1024 * 1024,
            disk_cache: None,
            prefetch_ahead: 3,
            prefetch_behind: 2,
            toolkit: format!("Cullr {}", env!("CARGO_PKG_VERSION")),
        }
    }
}

/// Request an application repaint after an event burst.
pub type Notifier = Arc<dyn Fn() + Send + Sync>;
/// EXIF and optional XMP for one indexed photo.
pub type MetadataItem = (ImageId, Option<ExifSummary>, Option<XmpData>);

/// Source photo with its stable session ID.
#[derive(Clone, Debug)]
pub struct ScannedEntry {
    /// Assigned ID.
    pub id: ImageId,
    /// Metadata collected without opening the source.
    pub file: NewEntry,
}

/// Destination for user-confirmed safe moves.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeleteMode {
    /// Move to the system Recycle Bin on eligible volumes.
    RecycleBin,
    /// Move into the source folder's rejected subdirectory.
    MoveToRejected,
}

/// Drive storage characteristics.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DriveKind {
    /// Fixed disk without a seek penalty.
    FixedSsd,
    /// Fixed disk with a seek penalty.
    FixedHdd,
    /// Removable media.
    Removable,
    /// Remote filesystem.
    Network,
    /// Kind unavailable.
    Unknown,
}

/// Volume information used by folder controls and the scheduler.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DriveInfo {
    /// Mount root.
    pub root: PathBuf,
    /// Display label.
    pub label: String,
    /// Estimated storage kind.
    pub kind: DriveKind,
    /// Whether the engine may request Recycle Bin moves.
    pub has_recycle_bin: bool,
    /// Whether the volume blocks writes.
    pub read_only: bool,
}

/// Immediate child folder and inexpensive index summary.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FolderInfo {
    /// Child path.
    pub path: PathBuf,
    /// Display name.
    pub name: String,
    /// Number of supported files immediately inside the child.
    pub image_count: u32,
    /// Whether immediate child folders exist.
    pub has_children: bool,
}

/// RAM cache statistics available to the UI.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Stats {
    /// Cache hits.
    pub hits: u64,
    /// Cache misses.
    pub misses: u64,
    /// Bytes held by cached pixel buffers.
    pub bytes: u64,
    /// Queued work counts ordered from Interactive through Background.
    pub queued: [usize; 6],
}

/// Sidecars still pending when the engine shut down.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ShutdownReport {
    /// Paths that were still pending or could not be persisted.
    pub unwritten: Vec<PathBuf>,
}

/// Commands accepted by the background engine.
#[derive(Debug)]
#[non_exhaustive]
pub enum Command {
    /// Open a folder and start a fresh session.
    OpenFolder {
        /// Folder to browse.
        path: PathBuf,
        /// Whether to index descendants.
        include_subfolders: bool,
        /// Whether the view groups matching sources.
        group_raw_jpeg: bool,
    },
    /// Request display and prefetch products.
    Navigate {
        /// Active session.
        session: SessionId,
        /// Focused photo.
        active: ImageId,
        /// Prefetch order.
        neighbors: Vec<ImageId>,
        /// Display product size.
        display_long_edge: u32,
        /// Also request original resolution.
        want_full: bool,
        /// Second photo requested at interactive priority in Compare.
        compare_candidate: Option<ImageId>,
    },
    /// Request visible and overscan thumbnails.
    VisibleThumbs {
        /// Active session.
        session: SessionId,
        /// Visible IDs.
        visible: Vec<ImageId>,
        /// Nearby IDs.
        overscan: Vec<ImageId>,
        /// Requested product bucket.
        bucket: ThumbBucket,
    },
    /// Update the Survey page's independent thumbnail budget.
    SurveyThumbs {
        /// Active folder session.
        session: SessionId,
        /// IDs on the current page, including the pinned reference.
        photos: Vec<ImageId>,
        /// Photo to promote ahead of other visible thumbnails.
        focused: Option<ImageId>,
        /// Tile-sized bucket, or None after leaving Survey.
        bucket: Option<ThumbBucket>,
    },
    /// Merge changed XMP properties.
    WriteXmp {
        /// Active session.
        session: SessionId,
        /// Existing or conventional sidecar path.
        sidecar: PathBuf,
        /// Changed properties.
        patch: XmpPatch,
    },
    /// Move confirmed items to safety.
    Delete {
        /// Active session.
        session: SessionId,
        /// Confirmed item IDs.
        items: Vec<ImageId>,
        /// Safe move destination.
        mode: DeleteMode,
    },
    /// List immediate child folders.
    ListSubfolders {
        /// Parent path.
        path: PathBuf,
    },
    /// Adjust the prefetch window.
    SetPrefetch {
        /// Following photos.
        ahead: u8,
        /// Preceding photos.
        behind: u8,
    },
    /// Close the active folder.
    CloseFolder,
    /// Reconcile the index with on-disk files.
    Rescan,
    /// Enumerate volumes.
    ListDrives,
    /// Set the limit in bytes.
    SetRamBudget(u64),
}

/// Events emitted after background operations.
#[derive(Debug)]
#[non_exhaustive]
pub enum Event {
    /// A new folder session is active.
    FolderOpened {
        /// Folder session.
        session: SessionId,
        /// Session root.
        root: PathBuf,
    },
    /// A batch of discovered images.
    ScanBatch {
        /// Folder session.
        session: SessionId,
        /// Discovered images.
        entries: Vec<ScannedEntry>,
    },
    /// The folder index is complete.
    ScanFinished {
        /// Folder session.
        session: SessionId,
        /// Number of images.
        total: usize,
        /// Indexing time.
        elapsed: Duration,
    },
    /// A batch of EXIF and sidecar results.
    MetadataBatch {
        /// Folder session.
        session: SessionId,
        /// Updated metadata.
        items: Vec<MetadataItem>,
    },
    /// A thumbnail is ready.
    Thumb {
        /// Folder session.
        session: SessionId,
        /// Photo ID.
        id: ImageId,
        /// Product bucket.
        bucket: ThumbBucket,
        /// Decoded pixels.
        image: Arc<DecodedImage>,
    },
    /// A display image is ready.
    Display {
        /// Folder session.
        session: SessionId,
        /// Photo ID.
        id: ImageId,
        /// Display pixels.
        image: Arc<DecodedImage>,
        /// Whether this display product is final.
        is_final: bool,
        /// Display histogram.
        histogram: Arc<Histogram>,
    },
    /// A full-resolution image is ready.
    Full {
        /// Folder session.
        session: SessionId,
        /// Photo ID.
        id: ImageId,
        /// Original resolution pixels.
        image: Arc<DecodedImage>,
    },
    /// A decode request failed.
    DecodeFailed {
        /// Folder session.
        session: SessionId,
        /// Photo ID.
        id: ImageId,
        /// Decoder error.
        reason: String,
        /// Whether the user can install a system extension.
        codec_missing: bool,
    },
    /// XMP write status changed.
    XmpStatus {
        /// Folder session.
        session: SessionId,
        /// Number of pending sidecars.
        pending: usize,
    },
    /// A sidecar could not be updated.
    XmpWriteFailed {
        /// Folder session.
        session: SessionId,
        /// Destination path.
        sidecar: PathBuf,
        /// Whether writes are blocked.
        read_only: bool,
    },
    /// Sidecar writes on this folder are blocked.
    FolderReadOnly {
        /// Folder session.
        session: SessionId,
        /// Session root.
        root: PathBuf,
    },
    /// External file changes.
    FsChanges {
        /// Folder session.
        session: SessionId,
        /// New images.
        added: Vec<ScannedEntry>,
        /// Removed source paths.
        removed: Vec<PathBuf>,
        /// Prior and new source paths.
        renamed: Vec<(PathBuf, PathBuf)>,
        /// Updated source paths.
        modified_images: Vec<PathBuf>,
        /// Externally updated sidecars.
        sidecars_changed: Vec<(PathBuf, Option<XmpData>)>,
    },
    /// The current volume went offline.
    DriveDisconnected {
        /// Folder session.
        session: SessionId,
        /// Offline volume root.
        root: PathBuf,
    },
    /// The current volume is online again.
    DriveReconnected {
        /// Folder session.
        session: SessionId,
        /// Online volume root.
        root: PathBuf,
    },
    /// A safe-delete request completed.
    DeleteFinished {
        /// Folder session.
        session: SessionId,
        /// Successfully moved IDs.
        removed: Vec<ImageId>,
        /// Paths that could not be moved.
        failed: Vec<(PathBuf, String)>,
    },
    /// The drive list is ready.
    Drives {
        /// Detected volumes.
        drives: Vec<DriveInfo>,
    },
    /// The child folder list is ready.
    Subfolders {
        /// Requested directory.
        path: PathBuf,
        /// Child directories, or an empty list when accompanied by a listing error.
        children: Vec<FolderInfo>,
    },
    /// An engine operation failed.
    Error {
        /// Human-readable problem.
        message: String,
    },
    /// RAM cache counters.
    Stats {
        /// RAM cache snapshot.
        stats: Stats,
    },
}
