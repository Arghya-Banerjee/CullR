# Cullr architecture

## Crate map

The workspace separates the desktop app, background engine, photo decoder, XMP sidecar library and active-folder domain model.

```text
cullr-app → cullr-engine → cullr-decode → cullr-core
    │            └───────→ cullr-xmp ───→ cullr-core
    └─────────────────────────────────→ cullr-core
```

| Crate | Responsibility and boundary |
|---|---|
| `cullr-app` | egui UI, input, active session and GPU textures. UI-thread work is limited to rendering, input and bounded event handling. |
| `cullr-engine` | Coordinator, workers, scanning, watching, caches, XMP writeback and safe moves. Commands enqueue immediately. The engine has no egui dependency. |
| `cullr-decode` | Embedded previews, decoders, orientation, color conversion, EXIF and histograms. Callers own scheduling and caches. |
| `cullr-xmp` | Namespace-aware XMP parsing, lossless field-level merge and atomic writes. The engine owns scheduling. |
| `cullr-core` | Domain model, catalog, views, selection, history and config. File I/O is confined to the config store. |

## Threading model

```text
UI thread ⇄ unbounded command and event channels ⇄ engine coordinator
  │                                                   ├─ priority decode and metadata workers
  ├─ texture preparation                              ├─ serialized XMP writer
  └─ debounced config persistence                     ├─ SQLite thumbnail writer
                                                      └─ debounced folder watcher
```

The UI owns the in-memory session. The coordinator owns folder sessions, scheduling and event batching. Worker count is available parallelism minus one, clamped to 2–12. A notifier requests repaint when events arrive.

## Data flow

- The engine assigns stable image IDs within a folder session. The UI drops events from earlier sessions.
- The UI applies edits immediately, records undo history and sends field-level patches. Items sharing a sidecar path share metadata.
- The writer merges edits into the latest sidecar on disk and replaces it atomically when needed. The watcher recognizes self-writes by content hash.
- Decode selects the smallest sufficient embedded preview and falls back to full RAW development when needed. Priorities and request epochs keep stale work away from I/O.
- The engine owns bounded pixel and thumbnail caches. The app owns GPU textures. Grid and Filmstrip render visible rows plus a small overscan.
- The UI handles events within a per-frame budget. Engine workers report decode panics as failures.

## Decode pipeline

TIFF, RAF and CR3 header walkers locate exact JPEG ranges. Small products use JPEG DCT scaling when the source is sufficiently large. RAW decode falls back to rawler and reports provisional previews so the engine can schedule a second stage. Raster formats decode before resizing. WIC scales HEIF and AVIF before RGBA conversion and assumes frames without EXIF orientation are upright. The pixel pipeline resizes, orients, converts to sRGB and premultiplies alpha.

## Background engine

The coordinator owns the current folder's index and scheduler. Each session has a volume gate. Workers hold a permit through decoder entry points that combine file reads with pixel processing, then release it before histogram computation and cache encoding. The coordinator owns the RAM LRU and emits cache stats. The disk cache has a single batching writer and thread-local read connections. The XMP writer coalesces pending edits and registers hashes for watcher echo suppression.

## Desktop workspace

The eframe UI owns the catalog, visible order, selection and history. Grid and Filmstrip share tile geometry for scroll extents, overscan, and hit testing, including the gutters between tiles. The bridge sends only changed navigation and visibility requests. The UI drains the engine event stream in bounded batches. Preparation of egui color images and tiled GPU uploads happens on a worker with a frame budget. Configuration writes are debounced on a separate thread and flushed at exit.

The shell mounts the search, status and filmstrip across the viewport. Titlebar toggles control whether each sidebar and the filmstrip mount. The left sidebar reserves the brand row and thumbnail sizing footer when visible. The workspace toolbar supplies a compact brand block when the left sidebar is hidden. The workspace toolbar spans the center and inspector and uses the viewport center to align the viewing modes with Search. The center column has a separate culling toolbar with fixed side zones and a centered control group that can scroll at narrow widths. Shared shell widgets draw disclosure rows and vector icons and put sidebar scroll thumbs in the gutters beside the workspace dividers. The XMP footer reads the writer's pending status and the app's existing journal of failed writes.

The Folders panel requests drives on first use and on manual refresh. The app caches lazy folder listings until refresh, and the engine reads the filesystem for each listing request. The panel retains expansion state and discards outstanding folder replies from before a refresh.

All folder entry points use the same open command. The app handles open acknowledgements in order and replaces its session when the latest open is acknowledged. A scope change targets the pending folder when one exists. The engine promotes running thumbnail work when a matching visible request arrives, so disk cache warmup can supply both the Grid and Filmstrip.

Survey owns an ordered shortlist, temporary removal history, pinned reference and
focus within the folder session. Filters and metadata edits can rebuild the Grid
and Filmstrip without rebuilding that shortlist. Compare uses its own pane state
so a return to Survey can resume the same shortlist and focus. Filmstrip drag
payloads include the folder session ID to prevent stale drops after switching
folders.

## From input to sidecar

A viewport key event becomes a normalized chord and resolves through the active keymap. The edit builder collects unique sidecar records for the target photos and records reversible field values. The catalog applies the edit synchronously and rebuilds its view when the changed fields affect membership or order. The engine receives a field-level patch and the XMP writer merges it into the current file before atomic replacement. Its content fingerprint suppresses the matching watcher echo.

Interactive display and full-resolution jobs precede neighbor prefetch, visible thumbnails, visible metadata, overscan and background jobs. Compare promotes both panes. Survey requests only the current page at a
tile-sized bucket, promotes its focused thumbnail, and retains the independent
Filmstrip bucket. The RAM cache retains decoded pixels and histograms. The optional SQLite cache stores 512-pixel JPEG thumbnails. Worker-side texture preparation registers flat textures and tiles on a per-frame budget.

Add camera format detection and embedded preview locators in the decoder. Add domain fields and patch mappings before exposing new metadata controls. Platform-specific calls belong in the Windows volume or WIC adapters.

## Windows distribution

The app embeds a transparent PNG for the running window. On Windows MSVC builds, the app build script compiles the matching multi-size ICO as a PE resource for Explorer. The Windows packaging script stages the same executable and license notices for the portable ZIP and the Inno Setup installer, which also uses the ICO.

## Project site

GitHub Pages publishes the project site from `docs/`. Jekyll renders the download homepage, user guide, and compatibility page with a shared layout. The site uses repository metadata for GitHub Releases and support links. Windows packages are distributed as release assets.
