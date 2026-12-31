# Windows verification

Run on the Windows test machine using disposable copies for safe-move and read-only tests. Record the Windows build, GPU, storage type, Rust version and full output from any failing command.

```powershell
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo bench -p cullr-core --bench view
cargo bench -p cullr-xmp --bench merge
cargo bench -p cullr-decode --bench decode
$env:CULLR_SAMPLES = "<camera-samples>"
cargo test -p cullr-decode -- --ignored
cargo run --release -p cullr-decode --example probe -- "<raw-folder>"
cargo run --release -p cullr-engine --example scan -- "<folder-with-2000-photos>" --watch
cargo run --release -p cullr-app -- "<raw-folder>"
```

Collect one source per supported RAW model family, several HEIC and AVIF files, an Adobe RGB JPEG, PNG with alpha, a 16-bit TIFF and portrait-orientation photos. Run scan timings on both SSD and removable media. Send the probe table, first-batch and ScanFinished times, F12 cache/queue figures and startup log entries. Benchmarks and QA targets are specified outcomes for verification.

## Requirements traceability

| Requirement | Implementation | Verification |
|---|---|---|
| FR-1.1 | engine scan and Windows volume adapter, app Folders | Expand a drive, check folder counts, pin and unpin a folder. |
| FR-1.2 | app actions and title bar | Open via Ctrl+O and drop a folder and a photo. |
| FR-1.3 | engine scan and app folders | Toggle subfolders and compare counts. |
| FR-1.4 | engine watcher and session reconciliation | Create, rename, modify and remove photos and sidecars externally. |
| FR-1.5 | core config and app startup | Open 16 folders and restart with restore on and off. |
| FR-2.1 | core formats, decode preview and RAW adapter | Decode the camera sample suite. |
| FR-2.2 | core formats, raster, JPEG and WIC | Decode an example of each raster and HEIF-family format. |
| FR-2.3 | decode pipeline, engine jobs and caches | Observe a provisional RAW preview replaced by a final image. |
| FR-2.4 | decode orientation and source EXIF | Compare portrait and mirrored images against a known viewer. |
| FR-2.5 | decode qcms adapter | Compare sRGB, Display P3, Adobe RGB and ProPhoto RGB references. |
| FR-2.6 | core catalog and app folders | Toggle RAW+JPEG grouping and edit metadata across twins. |
| FR-3.1 | app viewport and Loupe | Test Fit, Fill, 1:1, wheel anchoring and drag pan. |
| FR-3.2 | app virtualized photo gallery | Resize Grid cells and inspect stars, flags and labels. |
| FR-3.3 | app Compare and bridge | Drop Filmstrip photos onto both panes, move or swap Candidate, and check zoom sync and the divider. |
| FR-3.4 | app gallery and workspace | Navigate between modes with Filmstrip visible. |
| FR-3.5 | app layout and shortcuts | Press Tab with both focus visibility settings. |
| FR-3.6 | app bridge and engine scheduler | Check neighbor order and display latency with the scan probe. |
| FR-3.7 | app Survey and engine thumbnail scheduling | Keep a reference across pages, restore a removal, and return from Compare with the same focus. |
| FR-4.1 | core rating, app toolbar and photo painter | Apply 0–5 stars by key and by clicking. |
| FR-4.2 | core flags and app photo painter | Pick, reject and unflag. Check rejected dimming. |
| FR-4.3 | core labels, shortcuts and app toolbar | Toggle each color and bind Purple. |
| FR-4.4 | app actions | Toggle auto-advance and edit one photo and a batch. |
| FR-4.5 | core selection and app metadata | Ctrl+Click, Shift+Click, Ctrl+A and bulk-edit the selection. |
| FR-4.6 | core history and app actions | Undo and redo repeated single and batch changes. |
| FR-4.7 | app delete dialog and engine safe moves | Cancel once, then test each eligible destination on disposable copies. |
| FR-5.1 | core view and app filters | Combine flags, stars, labels and formats. |
| FR-5.2 | core view search | Run the view benchmark and search across multiple fields. |
| FR-5.3 | core view sort and app filters | Test all sort keys in both directions. |
| FR-6.1 | decode histogram and app inspector | Compare RGB and luma plots after switching photos. |
| FR-6.2 | decode EXIF and app inspector | Verify metadata against a known file. |
| FR-6.3 | app metadata, core edits and XMP | Edit text and keyword fields, then reopen the folder. |
| FR-7.1 | XMP sidecar path and engine scan | Verify the sidecar basename and existing letter case. |
| FR-7.2 | XMP atomic write and engine writer | Check replacement and temporary file cleanup. |
| FR-7.3 | XMP document and merge | Run merge fixtures and compare Lightroom develop settings. |
| FR-7.4 | XMP model and writer | Inspect rating and pick status in a rejected photo's sidecar. |
| FR-7.5 | engine writer and app status | Observe saving, synced and read-only states. |
| FR-8.1 | app layout and splitters | Drag all dividers to limits and reset by double-clicking. |
| FR-8.2 | app workspace and shortcut actions | Change Grid and Filmstrip thumbnail sizes independently. |
| FR-8.3 | app folding rails and accordions | Collapse each rail, tray and section, then reopen. |
| FR-8.4 | app persistence and core config | Restart and verify saved state and file location. |
| NFR-1 | app startup and engine folder open | Record five cold launches, target ≤500 ms. |
| NFR-2 | engine scan | Index 2,000 images from SSD, target ≤1 s. |
| NFR-3 | engine cache and app texture upload | Measure prefetched advances, target 16–35 ms. |
| NFR-4 | decode embedded preview | Run the probe cold on representative RAWs, target ≤50 ms average. |
| NFR-5 | app virtualized photo gallery | Scroll a 10,000-photo folder, target ≥60 FPS without UI I/O stalls. |
| NFR-6 | engine RAM cache | Check eviction after changing the configured budget. |
| NFR-7 | engine writer and XMP merge | Measure end-to-end write latency, target ≤20 ms on SSD. |

## v0.2.1 release checks

1. Open the same folder from Explorer drag and drop, the folder picker, and the sidebar. Repeat on Windows Pictures. A readable folder shows its photos, and a writable folder saves a rating to XMP.
2. Open an inaccessible folder and verify that indexing finishes with an error. Make one disposable sidecar read-only and confirm that another photo still saves its edits.
3. Resize both rails and scroll at normal and high DPI. The scroll thumbs stay beside the workspace divider. Try all three rating operators, then double-click a selected star and check that the operator stays selected at zero.
4. Select a burst large enough for multiple Survey pages. Press **N**, pin a reference, remove and restore a contender, and apply a rating with a filter active. The reference stays visible and the shortlist changes only when you add, remove, or restore a photo.
5. Open Compare from Survey and drop a Filmstrip photo onto each pane. Dropping the opposite pane's photo swaps the pair. Return to Survey and verify the original shortlist, page, and focus.
6. Launch the portable and installed versions. Check 0.2.1 in the app, verify the recolored aperture icon in the window, taskbar, Explorer, and installer, and run the packaging and checksum checks in [Releasing Cullr](RELEASING.md).

## Regression checklist

1. Start from a fresh clone and check Cargo resolution against the committed lockfile.
2. Launch without a folder. The window shows the empty culling workspace.
3. Capture the startup log. The first frame has a timing entry.
4. Open a folder from the title bar. Photos populate incrementally.
5. Open a different folder using Ctrl+O. The new path and photos replace the old session.
6. Drop a folder on the window. Its photos appear.
7. Drop a photo. Its parent opens and the photo is selected when visible.
8. Pin a folder. It appears under Pinned.
9. Unpin it. It disappears from Pinned.
10. Expand a parent folder. Children and immediate image counts appear.
11. Toggle Include subfolders. Nested photos enter or leave the view.
12. Open 16 distinct folders. The oldest falls out of the recent list.
13. Toggle RAW+JPEG grouping. The RAW represents a matched pair.
14. Ungroup a matched pair and rate one source. Both sources show the shared rating.
15. Press G. Grid opens.
16. Press E. Loupe opens on the same photo.
17. Press C. Compare opens with Select and Candidate.
18. Press Right and then Left in Grid. Focus moves in visible order.
19. Press Up and Down in Grid. Focus moves by row.
20. Shift-select a range across a filtered Grid. Only the visible range is selected.
21. Ctrl+Click one selected item. Its selection toggles.
22. Press Ctrl+A. All visible items are selected.
23. Use Enter or double-click. The photo opens in Loupe.
24. Choose Fit. The whole image is visible.
25. Choose Fill. The view is covered.
26. Set Windows scaling to 150% and select 1:1. Image pixels match physical screen pixels.
27. Press Space, then Z. The view toggles between Fit and 1:1.
28. Wheel over a visible detail. The detail stays under the pointer where the pan clamp permits.
29. Pan a cropped photo to an edge. The image stops at the edge.
30. Click the Navigator away from its center. The Loupe reframes when zoomed.
31. Press Right in Compare. Candidate advances and skips Select.
32. Press Up in Compare. Select and Candidate swap.
33. Click the left and right Compare panes. The focus outline follows the clicked pane.
34. Zoom with Sync enabled. Both panes use the same normalized pan and zoom.
35. Disable Sync and pan. Only the adjusted pane changes.
36. Drag and double-click the Compare divider. The divider moves and resets to 50%.
37. Inspect the Compare Filmstrip. S and C identify the pair.
38. Resize Grid thumbnails with [ and ]. Grid size changes within its configured range.
39. Resize Filmstrip thumbnails in Loupe. Only the Filmstrip size changes.
40. Drag and reset the left rail divider. It stays within 220–340 px and resets to 248 px.
41. Drag and reset the right rail divider. It stays within 250–360 px and resets to 280 px.
42. Drag and reset the Filmstrip divider. It stays within 76–240 px and resets to 88 px.
43. Collapse and reopen both rails and the tray. The controls restore their regions.
44. Press Tab twice. Focus Mode hides and restores the configured regions.
45. Use 1–5 and 0. The painted stars follow the selected rating.
46. Use P, X and U. Flags change and rejected tiles dim.
47. Use 6–9 twice for each color. The first press sets the label and the second clears it.
48. Click Purple. The purple label can be set and cleared.
49. Enable auto-advance and rate one item. The next item becomes active.
50. Rate a multi-selection with auto-advance enabled. The batch is edited without advancing.
51. Press Ctrl+Z and Ctrl+Y. The last edit reverses and reapplies.
52. Press Ctrl+Shift+Z after undoing. Redo works through the alternate chord.
53. Focus search via Ctrl+F and enter two words. Both words must match searchable metadata.
54. Combine a flag, rating, color and format filter. Only matches to all active filters remain.
55. Clear filters. The result set resets and sort is preserved.
56. Cycle the five sort keys in both directions. The primary sort and natural file-name ties are predictable.
57. Open the camera inspector on a known image. Camera, lens, exposure and capture fields agree with the reference.
58. Switch between a dark and bright photo. The histogram changes with the Display product.
59. Press I in Loupe and Compare. The EXIF overlay toggles and persists.
60. Edit Title, Caption, Creator and Copyright. Enter, Ctrl+Enter or focus loss commits the field.
61. Select photos with different titles and set one title. The Mixed hint is replaced by a batch value.
62. Undo the batch title. Each original title returns.
63. Paste comma-separated keywords. Keyword chips show deduplicated values.
64. Type a keyword prefix. Prefix suggestions appear before substring matches.
65. Choose a suggestion using arrows and Enter or Tab. The selected keyword becomes a chip.
66. Click a partial keyword across a selection. It becomes common to all targets.
67. Remove a keyword chip and undo. The keyword first clears, then returns.
68. Press ? after changing a keymap binding. Help reflects the active chord.
69. Unbind an action and add a conflicting shortcut. The blank binding is cleared and the later conflicting entry wins.
70. Press Delete and cancel. No source or sidecar moves.
71. Move disposable photos to _Rejected with a name collision. The group receives a consistent numbered stem.
72. Test Recycle Bin with disposable copies on a fixed disk. Eligible files move to the bin.
73. Open the delete dialog on a removable volume. The Recycle Bin option is absent.
74. Edit an XMP in Notepad with CullR open. The affected metadata refreshes.
75. Rename a matching photo outside CullR. The visible list reflects the rename.
76. Lock a writable-test SD card and reopen the folder. The read-only banner appears and browsing continues.
77. Unplug a reader while a photo is displayed. The cached image remains and a banner appears.
78. Reconnect the reader. The session reconciles and pending work resumes.
79. Close with unsaved XMP and retry after restoring access. The exit dialog offers Retry and the sidecar is written if access returns.
80. Open a corrupt RAW and a HEIF file with the codec missing. The view continues and shows the corresponding decode or codec message.
81. Scroll a folder with at least 10,000 photos and turn on F12. Visible photo products load and the overlay shows frame, queue and cache metrics.
82. Restart after changing layout, filters, and recent folders. The saved workspace and last folder restore.
83. Build and copy the portable EXE to another folder. The application launches and writes logs to local app data.

## Desktop redesign review

1. At 100%, 125%, and 150% display scaling, compare the single-row header and
   folder tree with the approved desktop concept. Resize the window and rails
   and confirm the view buttons, search, switches, and splitters remain usable.
2. Drag the filmstrip between its minimum and maximum heights. Adjust its
   thumbnail size in the left sidebar, collapse and expand the tray, and confirm
   that selection and Compare markers continue to track the current view.
3. Switch between portrait and landscape photos. Grid and Filmstrip keep their
   gutters and preserve aspect ratio. Clicking a gutter leaves selection intact.
4. At the smallest Grid size, check a long filename and apply a rating, flag,
   and standard color label. Verify five stars, a flag, and a color square fit
   the caption. Clearing the label removes the swatch.
5. Open a folder with thousands of photos and scroll quickly in both galleries.
   Check that photo order, keyboard navigation, and range selection are correct.
6. Reopen the same folder from Open Folder, Recent, and Pinned. Scroll Grid and
   Filmstrip and verify that readable photos load a thumbnail as they enter view.
7. Enable Include Subfolders in a folder with photos at two levels. Verify that
   nested photos appear, and disappear when it is disabled. Repeat while switching
   folders and check that the final setting applies to the newly selected folder.
8. Expand a drive and create or remove a subfolder in Explorer. Click the refresh
   icon once and confirm the folder list reflects the change. Repeat after
   connecting or ejecting a drive and check the drive list.

## Follow-up after the desktop redesign

- Compare zoom sync. The Part 1 tester could not locate the checkbox. Verify
  that it is visible and checked in a fresh session, then turn it off and
  confirm that zooming either pane leaves the other pane unchanged.
- Zoom rendering. The Part 1 tester reported darker, noisier photos after
  zooming in Loupe and Compare. Capture before and after screenshots using
  the same file, and record the camera model, file type, zoom level, and
  whether the Preview or Loading 1:1 indicator was visible. Check whether
  the change coincides with a transition to a different decoded product.

## Lightroom Classic

End-to-end import of CullR-written XMP is pending verification. Record the Lightroom Classic version, RAW extension and camera model, XMP fields tested, and observed results.

1. Make a disposable folder with about 20 proprietary RAW photos. Include a few edited in Lightroom with existing XMP sidecars, and keep copies of those sidecars.
2. Open the folder in CullR. Apply ratings, standard color labels, titles, captions, keywords and several reject flags. Close CullR after writes finish.
3. Import the folder in Lightroom Classic with **Add**. Record which ratings, colors, titles, captions and keywords appear after import. Check that CullR-only reject flags do not transfer.
4. Compare the preserved Camera Raw settings with the originals. Diff each original and edited sidecar and inspect the `crs:` properties.

   ```powershell
   fc.exe /N "<before.xmp>" "<after.xmp>"
   ```
