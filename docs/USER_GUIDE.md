---
layout: default
title: User guide
description: Learn how to review photos, use culling shortcuts, and configure CullR on Windows.
permalink: /guide/
---

# CullR user guide

CullR is a Windows photo viewer for reviewing RAW and raster photos and saving culling decisions in XMP sidecars.

## Open and review a folder

Use **Open Folder…** or drop a folder onto the window. Dropping a photo opens its parent folder and selects the file when it is visible. The Folders rail shows pinned and recent folders and available drives. Expand a folder to see immediate child folders and their photo counts. Right-click a folder to pin it or open it in Explorer. **Include subfolders** adds photos from nested directories. **Group RAW + JPEG** shows matching files together and keeps their metadata shared.

Click the circular arrows in the **Folders** header to refresh drives and expanded directories after connecting storage or changing folders outside Cullr. The title bar toggles the left sidebar, inspector, and Filmstrip.

- **Grid** is the contact sheet. Click a photo to select it, use Ctrl+Click to toggle selection, or use Shift+Click to select a range. Double-click or press Enter to open the Loupe.
- **Loupe** shows one photo. Choose Fit, Fill or 1:1, scroll to zoom around the pointer, and drag to pan. The Navigator shows the visible portion of the image.
- **Compare** places the Select and Candidate side by side. Left and Right move the Candidate, Up swaps the photos, and clicking a pane focuses it. Sync links zoom and pan. Drag the divider to resize the panes. Drag a photo from the Filmstrip onto either pane to use it there. Dropping a photo already in the other pane swaps the pair.
- **Filmstrip** follows the active item across views. The left sidebar footer has separate thumbnail size controls for Grid and Filmstrip.
- The **Histogram** shows RGB and encoded luma for the display image. The File and Camera panel shows the source information and EXIF.

## Review a shortlist in Survey

1. Select a burst in Grid and press **N**. Add more photos by dropping them onto Survey from the Filmstrip or by Ctrl-clicking them in the Filmstrip.
2. Click a photo or use the arrow keys to focus it. **Remove** and **Backspace** take it out of the shortlist. **Restore** or **Shift+Backspace** puts the most recent removal back in its original order.
3. Choose **Pin reference** to keep that photo visible while paging through contenders. Focus a contender and choose **Compare** or press **C**. Choose **Back to Survey** or press **N** to return to the same shortlist, page, and focus.

The shortlist belongs to the open folder. Select another group in Grid, then use **Use selection** in Survey to start a new shortlist. Ratings, flags and labels apply to the focused Survey photo and are saved to XMP. Shortlist removals are separate from metadata undo and file moves.

## Cull and filter

Ratings, flags, colors, metadata and keywords apply to the Grid selection or to the focused photo in Loupe, Compare, or Survey. **Auto-advance** moves to the following image after a single-photo culling edit outside Survey. Undo and redo apply to ratings, flags, labels and library metadata. Keyword suggestions come from the folder and recent keyword history.

The Search field searches file names, titles, captions and keywords. Every search word must appear. The Filters rail combines flags, rating, colors and format. Sort by capture time, file name, rating, size or modification time. **Clear filters** also clears the search field and preserves the sort.

Select photos and press Delete to confirm a safe move. The dialog offers the Windows Recycle Bin on eligible fixed volumes and **Move to _Rejected folder** for local moves. Removable and network volumes offer the folder move. Matching RAW and JPEG companions and unshared XMP sidecars move with the photos. CullR's Undo history covers metadata edits. Use the Windows Recycle Bin or Explorer to recover files after a move.

## Shortcuts

| Shortcut | Action |
|---|---|
| ← / → | Previous or next photo, or move Candidate in Compare |
| ↑ / ↓ | Move one row in Grid or Survey. Up swaps the Compare panes |
| Shift + arrows | Extend the Grid selection |
| E / G / C / N | Loupe / Grid / Compare / Survey |
| Backspace / Shift+Backspace | Remove / restore a photo in Survey |
| Enter | Open the selected photo in Loupe |
| Z or Space | Toggle Fit and 1:1 |
| 1–5 / 0 | Set or clear the star rating |
| P / X / U | Pick / reject / unflag |
| 6 / 7 / 8 / 9 | Toggle red / yellow / green / blue |
| [ / ] | Shrink or grow thumbnails in the current view |
| Tab | Toggle Focus Mode |
| I | Toggle the EXIF overlay |
| Ctrl+O | Open Folder |
| Ctrl+F | Focus the search field |
| Ctrl+A | Select all visible photos |
| Ctrl+Z | Undo |
| Ctrl+Y or Ctrl+Shift+Z | Redo |
| Esc | Clear selection or close a dialog |
| Delete | Confirm a safe move |
| ? | Show current shortcuts |
| F12 | Toggle the performance overlay |

Click the purple label in the toolbar or bind it in the config. Auto-advance is also bindable.

## Formats and XMP

- Camera RAW — ARW, CR3, CR2, NEF, NRW, RAF, RW2, ORF, DNG, PEF and SRW
- Raster — JPG/JPEG, PNG, WebP, TIF/TIFF and BMP
- HEIF family — HEIC, HEIF and AVIF

CullR writes edits to a sidecar next to the original photo. **Saving…** indicates pending writes. **XMP synced** indicates that the active queue has drained. A read-only folder shows a banner. CullR displays decode errors in the photo workspace and reports unsaved writes at exit.

The maintainer has manually checked opening and viewing photos, star ratings, and color labels in CullR. Lightroom Classic import of CullR-written XMP has not been verified end to end.

For proprietary RAW files, ratings, standard color labels, title, caption and keywords are intended to travel in the XMP sidecar. Lightroom Classic generally reads embedded metadata for JPEG, TIFF, PNG, DNG and HEIC, so automatic handoff from CullR’s sidecars should not be expected for those formats. Pick and reject flags are CullR-only. CullR makes field-level edits designed to preserve unrelated Camera Raw settings. See [compatibility](COMPATIBILITY.md) for expectations and limits.

## Configuration

Settings are stored in `%APPDATA%\Cullr\config.toml`. Close CullR before editing the file. A malformed file is backed up beside the config and defaults are loaded.

| Section | Keys and defaults |
|---|---|
| `ui` | `left_rail_width = 248` (220–340), `right_rail_width = 280` (250–360), `filmstrip_height = 88` (76–240), `grid_thumb_size = 180` (80–400, step 20), `filmstrip_thumb_size = 72` (48 to the tray height minus 16 px), `auto_advance = false`, `dim_rejected_opacity = 0.55` (0–1) |
| `ui` | `left_rail_collapsed = false`, `right_rail_collapsed = false`, `filmstrip_collapsed = false`, `focus_hides_filmstrip = true`, `show_exif_overlay = false`, `compare_split = 0.5` (0.2–0.8 in Compare) |
| `cache` | `max_ram_mb = 1536` (512–8192 MiB), `prefetch_ahead = 3`, `prefetch_behind = 2`, `enable_disk_thumb_cache = true` |
| `files` | `group_raw_jpeg = true`, `include_subfolders = false`, `recent_folders = []` (15 entries), `pinned_folders = []`, `restore_last_folder = true`, `last_folder = ""`, `recent_keywords = []` (200 entries) |
| `window` | `x = 0`, `y = 0`, `width = 1280`, `height = 800`, `maximized = false` |
| `view` | `mode = "grid"` (`grid`, `loupe`, `compare`), `sort_key = "capture_time"` (`capture_time`, `file_name`, `rating`, `file_size`, `modified`), `sort_descending = false` |
| `view` | `filter_flags = []` (`picked`, `unflagged`, `rejected`), `filter_rating_op = ""` (`at_least`, `exactly`, `at_most`), `filter_rating = 0` (0–5), `filter_labels = []` (`red`, `yellow`, `green`, `blue`, `purple`), `filter_formats = []` (`raw`, `heif`, `jpeg`, `other`) |
| `keymap` | Action names mapped to shortcut strings. The default table is empty. |

Use `Ctrl`, `Shift`, and `Alt` before the key, separated by `+`. An empty string clears the action's bindings. If custom entries share a chord, the later entry takes precedence. Open shortcut help with **?** to see the active map.

```toml
[keymap]
label_purple = "Shift+9"
toggle_auto_advance = "A"
```

| Group | Available action names |
|---|---|
| Navigation | `next_photo`, `prev_photo`, `grid_up`, `grid_down`, `open_selected`, `select_all` |
| Culling | `rating_0` through `rating_5`, `pick`, `reject`, `unflag`, `label_red`, `label_yellow`, `label_green`, `label_blue`, `label_purple`, `undo`, `redo`, `toggle_auto_advance` |
| Views | `view_loupe`, `view_grid`, `view_compare`, `view_survey`, `survey_remove`, `survey_restore`, `toggle_zoom`, `grow_thumbnails`, `shrink_thumbnails`, `toggle_focus_mode`, `toggle_exif_overlay` |
| Files and workspace | `open_folder`, `delete`, `focus_search`, `escape`, `show_shortcut_help`, `toggle_performance_overlay` |

## Windows requirements and troubleshooting

- Windows 10 build 19045 or later, or Windows 11, on x64.
- HEIC/HEIF requires Microsoft's HEIF Image Extensions and HEVC Video Extensions. AVIF requires the AV1 Video Extension.
- The optional thumbnail cache is in `%LOCALAPPDATA%\Cullr\cache\thumbs.sqlite3`. The release log is in `%LOCALAPPDATA%\Cullr\logs\cullr.log`.
- If a folder goes offline, reconnect the volume and watch for the reconnect banner. For a decode problem, include the file format, Windows build, and relevant log lines.

## Build from source

Install rustup and Visual Studio 2022 Build Tools with **Desktop development with C++**, then run:

```powershell
cargo run --release -p cullr-app -- "<folder>"
```

The project repository includes a release guide and a Windows QA checklist.

## License

Licensed under either the MIT license or the Apache License, Version 2.0 at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in CullR by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
