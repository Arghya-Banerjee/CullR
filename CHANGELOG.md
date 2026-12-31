# Changelog

All notable changes to this project will be documented in this file.

The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.2.1]

### Added

- Survey reviews a folder-scoped shortlist in pages. Remove and restore photos
  without touching the originals, pin a reference across pages, and return from
  Compare to the same shortlist and focus.
- Drag a Filmstrip photo onto either Compare pane to replace it. Drag or
  Ctrl-click a Filmstrip photo in Survey to add it to the shortlist.
- Log folder setup, first index batch, scan completion, and first preview delivery
  at debug level to help diagnose slow folder opens.

### Changed

- Use five gold stars and a separate operator to filter ratings. Double-click a
  star to set the threshold to zero.
- Align both sidebar scrollbars with the workspace dividers.
- Refresh the aperture icon, desktop accents, banner and project badges with
  a sky-blue and spring-green palette.

### Fixed

- Fix a compiler warning on Survey and Compare outline widths.
- Open readable Windows Pictures folders without treating the folder's Explorer
  read-only attribute as a write restriction.
- Finish indexing with an error when the selected directory cannot be read,
  including when the path is dropped from Explorer.
- Keep edits to other photos available when an individual sidecar denies writes.

## [0.2.0]

### Added

- Add a one-shot Folders refresh for drives and expanded directories.
- Scan Windows release assets with VirusTotal after publication when configured.

### Changed

- Move panel toggles into the titlebar and preserve the brand when sidebars
  and the filmstrip are hidden.
- Use vector controls, line-free section headers, Segoe UI regular and
  semibold when available, and dark scrollbars across the workspace.
- Restore the original transparent icon, align the three viewing modes under
  Search, and give the center culling toolbar distinct selection, editing,
  and auto-advance areas.
- Brighten the desktop shell and add a balanced rating grid and compact
  sizing footer.
- Group photo counts with their filenames and folder paths, and refine the
  inspector, culling controls, and filmstrip scrollbar.
- Separate Grid and Filmstrip photos with gutters, clarify selection, and
  show a square color-label swatch in Grid captions.
- Redesign the workspace with a slate palette, centered search, folder
  breadcrumbs, and culling controls between the two sidebars.
- Show an image-only, resizable filmstrip with an 88 px default height and
  move both thumbnail size controls into the left sidebar.
- Add live rating counts, an exposure summary, and pending and failed XMP
  status in the footer.
- Separate histogram, file details, metadata, and keywords in the inspector.
- Show the CullR icon and package version above the folder sidebar.
- Improve the grouping and narrow-width layout of folders, filters, and Grid sizing.
- Separate folder opening, view switching, and photo search in the desktop title bar.
- Give the left rail a dedicated resize target beside the folder controls.
- Refine desktop typography and control states, clarify workspace boundaries,
  and reserve room for the Compare zoom sync control.
- Use CullR as the project name in the documentation and project site.

### Fixed

- Show thumbnails when a visible request joins an in-progress disk-cache warmup.
- Apply Include Subfolders to the latest folder during a switch or reload.
- Fix a UI freeze when clicking Folders section and group headers.
- Restore the desktop build by fixing the safe-delete dialog's drive lookup.
- Use explicit single-precision stroke widths to support newer Rust compilers.

## [0.1.0] - 2026-12-29

### Added

- Rust workspace, Windows CI and a native wgpu window for validating startup.
- Shared-sidecar photo catalog, culling edits, ordered selection, undo, filters, search, shortcuts and TOML preferences.
- Namespace-aware XMP reads and byte-preserving field-level updates with atomic replacement.
- Bounded RAW preview discovery, photo decoding, EXIF summaries, image orientation, sRGB conversion, histograms and JPEG thumbnail encoding.
- Background folder scanning and watching, priority decode jobs, RAM and SQLite thumbnail caches, XMP writeback, and safe file moves.
- Desktop workspace with folders, Grid, Loupe, Filmstrip, culling shortcuts, search, filters and persisted layout.
- Compare with synchronized zoom, Navigator, RGB and luma histogram, EXIF overlay, batch metadata and keywords, shortcut help and custom bindings.
- Safe-delete confirmation and a retry option for unsaved XMP writes.
- Procedural window icon, release instructions and Windows verification checklist.
- Add Windows x64 portable and per-user installer packaging with SHA-256 checksums.
- Add GitHub issue and pull request templates, a contribution guide, and security reporting instructions.
- Add a GitHub Pages site for downloads, the user guide, and format and XMP compatibility.

### Changed

- Give both Compare panes interactive decode priority and keep background cache warming out of the GPU upload queue.
- Improve aperture contrast in the shared README and site banner.
- Expand the README with a sample contact sheet, Windows download warnings,
  checksum instructions, and guidance on XMP, safe moves, and troubleshooting.
- Use the same CullR aperture artwork in the README banner, window, executable, and installer.
- Document the manually checked photo review features and the pending Lightroom Classic handoff checks.
- Move full shortcuts and configuration details into a dedicated user guide.
- Expand the release guide with Windows packaging checks and GitHub publishing commands.
- Add copy-ready first-release notes and the GitHub fields for publishing v0.1.0.

### Fixed

- Preserve shortcut override order from the TOML file.
- Resolve strict Clippy failures from nested conditions and remove the unused direct Rayon workspace declaration.
- Restore XMP parser compatibility with quick-xml 0.43.
- Resolve strict Clippy diagnostics in XMP parsing and writing.
- Address additional strict Clippy diagnostics in the decoder, worker engine, and desktop UI, including panel sizing and Windows-specific imports.
- Reject embedded JPEG previews whose byte ranges extend past the end of a RAW file.
- Fix strict Clippy diagnostics in the catalog and XMP benchmarks and the read-only sidecar test.
- Address strict Clippy diagnostics in fixed-width decoder and icon pixel processing.
- Fix strict Clippy diagnostics in synthetic decoder test fixtures.
- Fix the Windows engine build by converting the storage seek-penalty flag to a Rust boolean and removing stale imports.
- Fix strict Clippy diagnostics in engine startup, safe moves, and sidecar watching.
- Fix desktop warnings for stroke widths, statement formatting, and ownership.
- Preserve third-party attribute line endings when editing adjacent XMP fields.
