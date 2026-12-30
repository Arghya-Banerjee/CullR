<p align="center">
  <img src="docs/assets/cullr-banner.jpg" alt="Cullr — RAW photo culling for Windows" width="100%">
</p>

<h1 align="center">Cullr</h1>

<p align="center"><strong>A folder-first RAW photo viewer and culling tool for Windows.</strong></p>

<p align="center">
  <a href="#download-and-install"><strong>↓ Download</strong></a> ·
  <a href="#windows-security-warnings">Windows warnings</a> ·
  <a href="#your-first-cull">Quick start</a> ·
  <a href="#xmp-and-lightroom-classic">Lightroom Classic</a> ·
  <a href="docs/USER_GUIDE.md">User guide</a>
</p>

<p align="center"><small>Windows x64 · Rust · Local folders and drives · XMP sidecars</small></p>

Cullr is a native Windows photo viewer for the first pass through a shoot. Open the folder where your files already live, scan a contact sheet, zoom into a frame, and compare near-duplicates side by side. Ratings, labels, flags, and descriptive metadata are saved in companion XMP files. There’s no import step, account, or cloud sync.

## Download and install

Open **Releases** on this GitHub repository and expand **Assets** for the release you want. Download one package and the matching `SHA256SUMS.txt` from that same release.

### Windows security warnings

> [!WARNING]
> Cullr’s release packaging currently produces **unsigned** binaries. Microsoft Defender SmartScreen may show **Windows protected your PC**, an **Unknown publisher** notice, or a download reputation warning. Verify the release source and checksum before deciding whether to run the file. A matching checksum checks the download against the published copy. It provides no publisher signature or malware assessment. [Microsoft’s SmartScreen guidance](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation)

In PowerShell, open the folder containing the downloaded package and checksum file. Run the command for your package, then display the published checksums.

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\Cullr-Setup-x64.exe
Get-FileHash -Algorithm SHA256 -LiteralPath .\Cullr-Portable-x64.zip
Get-Content -LiteralPath .\SHA256SUMS.txt
```

Compare the full hash with the line for the exact filename. If it differs, discard the download and fetch a fresh copy from Releases. If Windows reports a malware detection, stop and report the exact warning and release version. On a managed PC or a device where Smart App Control blocks the launch, follow the device policy or ask your administrator. Keep Windows security protections enabled.

### Choose a package

| Package | How to use it |
| --- | --- |
| **Cullr-Setup-x64.exe** | Run the per-user installer, then launch **Cullr** from Start. Uninstall from **Settings → Apps**. |
| **Cullr-Portable-x64.zip** | Choose **Extract All** in Explorer, then run `cullr.exe` from the extracted folder. The portable build still stores preferences, logs, and its optional cache in your Windows profile. |

Choose the named package above. GitHub’s **Source code** archives contain the project files. If no Windows assets have been published, [build from source](#build-from-source).

Cullr targets **Windows 11** and **Windows 10 build 19045 or later**, on **x64**. Press <kbd>Win</kbd>+<kbd>R</kbd> and enter `winver` to check your Windows build. See [supported formats](#formats-and-codecs) for the extra Windows codecs needed by HEIC, HEIF, and AVIF.

## Your first cull

<p align="center">
  <img src="docs/assets/cullr-contact-sheet.jpg" alt="Three example frames from a coastal shoot, including two successive photographs of a gull in flight" width="100%">
  <br>
  <sub>Generated photo examples showing the kind of near-duplicate frames you can compare in Cullr.</sub>
</p>

1. **Open a folder.** Press <kbd>Ctrl</kbd>+<kbd>O</kbd> or drop a folder into the window. The Folders rail shows drives and recent or pinned folders. Turn on **Include Subfolders** when a shoot spans several directories.
2. **Scan in Grid.** Press <kbd>G</kbd> for a contact sheet. Use the arrow keys to move, <kbd>Ctrl</kbd>+click to toggle photos in the selection, and <kbd>Shift</kbd>+click to select a range. The filmstrip follows the active photo.
3. **Inspect in Loupe or Compare.** Press <kbd>E</kbd> to inspect one frame, or <kbd>C</kbd> to put the Select and Candidate side by side. Turn on **Sync** to compare the same detail in both panes. <kbd>Z</kbd> toggles Fit and 1:1.
4. **Mark your keepers.** Press <kbd>P</kbd> to pick, <kbd>X</kbd> to reject, or <kbd>1</kbd>–<kbd>5</kbd> to rate. Enable **Auto-advance** for single-photo culling. In Grid, edits apply to the selection. In Loupe, they apply to the active photo. In Compare, they apply to the focused pane.
5. **Verify and finish.** Combine filters for flags, rating, color, and format, or search file names, titles, captions, and keywords. Check for **XMP synced** and any write-error banner before closing the app or ejecting a drive.

### Shortcuts for a keyboard-led pass

| | Action | Keys |
| :---: | --- | --- |
| ▦ | Grid / Loupe / Compare | <kbd>G</kbd> / <kbd>E</kbd> / <kbd>C</kbd> |
| ◀ ▶ | Previous / next photo, or move Candidate in Compare | <kbd>←</kbd> / <kbd>→</kbd> |
| ⊕ | Toggle Fit and 1:1 | <kbd>Z</kbd> or <kbd>Space</kbd> |
| ★ | Rate / clear rating | <kbd>1</kbd>–<kbd>5</kbd> / <kbd>0</kbd> |
| ⚑ | Pick / reject / unflag | <kbd>P</kbd> / <kbd>X</kbd> / <kbd>U</kbd> |
| ◆ | Toggle red / yellow / green / blue | <kbd>6</kbd> / <kbd>7</kbd> / <kbd>8</kbd> / <kbd>9</kbd> |
| ↶ | Undo / redo a metadata edit | <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Y</kbd> |

Click the purple label in the toolbar. Press <kbd>?</kbd> for your active shortcuts. The [user guide](docs/USER_GUIDE.md#shortcuts) covers Focus Mode, thumbnail sizing, and custom bindings.

The Inspector shows a read-only RGB and luma histogram and EXIF details such as camera, lens, exposure, and capture time. You can edit title, caption, creator, copyright, and keywords. Grid selections support batch edits. Use your photo editor for exposure changes, cropping, or RAW development.

## Before working on originals

> [!IMPORTANT]
> Keep a backup of the photos **and their existing sidecars**. For your first run, use a writable folder containing copies from your own camera. Check that a rating survives reopening the folder and confirm the handoff in your other software before culling an entire shoot.

- **Metadata edits update XMP files.** Cullr leaves image contents intact when you rate, label, flag, or edit library metadata. It updates the relevant fields in the current sidecar and is designed to preserve unrelated third-party metadata. Avoid editing the same fields in two apps at once.
- **Same folder and stem means shared metadata.** `DSC_0042.NEF` and `DSC_0042.JPG` share `DSC_0042.xmp`. Turning **Group RAW + JPEG** off changes how the files are displayed. Both still use the same sidecar.
- **Read-only and disconnected drives can interrupt saving.** A locked SD card or a folder without write permission can still be browsed, but your edits may remain in memory. Check the status and any error banner before removing the drive. If you see **Unsaved XMP changes** when closing, restore access and choose **Retry**. **Quit anyway** discards writes that still could not be saved.
- **Rejecting and moving are separate actions.** <kbd>X</kbd> marks a reject. <kbd>Delete</kbd> opens a confirmation to move the selected photo or photos. Eligible fixed drives offer the Recycle Bin. Removable and network volumes offer a `_Rejected` folder. Read the confirmation for companions and sidecars included in the move. Recover moved files using the Recycle Bin or Explorer. Cullr’s undo history covers metadata edits.

## Formats and codecs

| Family | Supported extensions and requirements |
| --- | --- |
| Camera RAW | ARW, CR3, CR2, NEF, NRW, RAF, RW2, ORF, DNG, PEF, SRW |
| Raster | JPG, JPEG, PNG, WebP, TIF, TIFF, BMP |
| HEIC / HEIF | Microsoft **HEIF Image Extensions** and **HEVC Video Extensions** |
| AVIF | Microsoft **AV1 Video Extension** |

RAW support varies by camera and file variant. Cullr uses the embedded preview when it is large enough for the requested view and can decode the RAW for more detail. A damaged or unsupported file may show a decode placeholder. For HEIF-family errors, check the Windows extensions listed above. See the [compatibility notes](docs/COMPATIBILITY.md) for the scope of testing.

## XMP and Lightroom Classic

Cullr writes `<basename>.xmp` beside the photo. Keep that file alongside the photo when backing up, renaming, or moving the shoot.

| Workflow | What to expect |
| --- | --- |
| **Proprietary RAW** | Ratings, default color-label names, titles, captions, and keywords are intended to carry through the XMP sidecar. Test with copies from your camera and verify the results after importing or reading metadata in Lightroom Classic. |
| **JPEG, TIFF, PNG, DNG, and HEIC** | Lightroom Classic generally reads embedded metadata for these formats. Expect Cullr’s edits to stay in the companion sidecars. |
| **Pick / reject flags** | Cullr stores these in its own XMP namespace. Use stars or standard color labels for marks you want to carry over to Lightroom Classic. |
| **Custom Lightroom label sets** | Cullr writes the default English label names. Check that the receiving label set maps those names to the colors you expect. |

> [!NOTE]
> The maintainer has manually checked opening and viewing photos, star ratings, and color labels in Cullr. Lightroom Classic handoff remains unverified end to end. That manual check covers the sample files used, with broader camera, codec, and installer coverage still pending. [Compatibility and verification details](docs/COMPATIBILITY.md)

## Troubleshooting and local files

| If you see | What to check |
| --- | --- |
| Photos are missing from a folder | Clear active filters and search. Check **Include Subfolders** and the file extensions. Reconnect the source volume if it was unplugged. |
| A HEIC or AVIF frame fails to decode | Confirm the corresponding Windows codecs are installed. If it still fails, report the camera or source app, extension, and exact message. |
| A rating disappears after reopening | Look for an XMP write error or a read-only banner. Check that the correct same-stem sidecar exists in the source folder and that Cullr can write there. |
| Cullr fails to open or install | Record the exact Windows prompt, package type, Windows build, and release version. For a startup error after launch, check the log path below. |

| Stored data | Windows path |
| --- | --- |
| Layout, preferences, recent folders, and custom shortcuts | `%APPDATA%\Cullr\config.toml` |
| Optional thumbnail cache | `%LOCALAPPDATA%\Cullr\cache\thumbs.sqlite3` |
| Release log | `%LOCALAPPDATA%\Cullr\logs\cullr.log` |
| Culling decisions and library metadata | Companion `.xmp` files in your photo folders |

Close Cullr before editing the configuration. To report an issue, use the repository’s **Issues** tab with the steps to reproduce, relevant log lines, and a screenshot if it helps. Review logs for private file paths and share sample photos only when you have permission. Follow the [security reporting instructions](SECURITY.md) for vulnerabilities.

## Build from source

On Windows x64, install [Rust via rustup](https://rustup.rs/) and Visual Studio 2022 Build Tools with **Desktop development with C++** and a Windows SDK. From the repository root, build and launch Cullr.

```powershell
cargo build --release -p cullr-app
.\target\release\cullr.exe
```

If the build cannot find `rc.exe`, use Developer PowerShell for Visual Studio or set `CULLR_RC` to the absolute path of the Windows SDK resource compiler. For package creation, see the [release guide](docs/RELEASING.md).

## Project links

- [User guide](docs/USER_GUIDE.md) for the full workspace, shortcuts, and configuration.
- [Compatibility](docs/COMPATIBILITY.md) and [Windows QA](docs/QA.md) for format support and hands-on checks.
- [Architecture](ARCHITECTURE.md) and [contributing](CONTRIBUTING.md) for working on the Rust workspace.
- [Changelog](CHANGELOG.md) and [GitHub Pages guide](docs/PAGES.md) for release history and site publishing.

<div align="center">
  <img src="crates/cullr-app/assets/cullr.png" alt="Cullr aperture icon" width="48">
</div>

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at your option.
