<p align="center">
  <img src="docs/assets/cullr-banner.jpg" alt="CullR — RAW photo culling for Windows" width="100%">
</p>

<h3 align="center">A folder-first RAW photo viewer and culling tool for Windows.</h3>

<p align="center">
  Open the folder where your files already live, scan a contact sheet, zoom into a frame, and compare near-duplicates side by side.<br>
  Written in Rust. No import step, no account, no cloud sync—just fast local culling with XMP sidecars.
</p>

<p align="center">
  <a href="https://github.com/Arghya-Banerjee/CullR/releases/latest">
    <img src="https://img.shields.io/github/v/release/Arghya-Banerjee/CullR?style=flat-square&label=download&labelColor=242424&color=7c3aed" alt="Latest release">
  </a>
  <a href="https://github.com/Arghya-Banerjee/CullR/releases">
    <img src="https://img.shields.io/github/downloads/Arghya-Banerjee/CullR/total?style=flat-square&label=downloads&labelColor=242424&color=3f3f46" alt="Total downloads">
  </a>
  <a href="#download-and-install">
    <img src="https://img.shields.io/badge/Windows%2010%20%2F%2011-x64-3f3f46?style=flat-square&labelColor=242424" alt="Windows 10/11 x64">
  </a>
  <a href="https://hits.sh/github.com/Arghya-Banerjee/CullR/">
    <img src="https://hits.sh/github.com/Arghya-Banerjee/CullR.svg?style=flat-square&label=visits&labelColor=242424&color=3f3f46" alt="Repo visits">
  </a>
  <a href="LICENSE-MIT">
    <img src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-3f3f46?style=flat-square&labelColor=242424" alt="Dual licensed MIT or Apache 2.0">
  </a>
</p>

<p align="center">
  <a href="https://github.com/Arghya-Banerjee/CullR/releases/latest">
    <img src="https://img.shields.io/badge/DOWNLOAD%20FOR%20WINDOWS-7c3aed?style=for-the-badge&logo=windows&logoColor=white" alt="Download for Windows">
  </a>
  <a href="https://github.com/Arghya-Banerjee/CullR/releases">
    <img src="https://img.shields.io/badge/PORTABLE%20ZIP-1f1f23?style=for-the-badge&logo=powershell&logoColor=d4d4d8" alt="Portable ZIP">
  </a>
  <a href="docs/USER_GUIDE.md">
    <img src="https://img.shields.io/badge/USER%20GUIDE-1f1f23?style=for-the-badge&logo=bookstack&logoColor=d4d4d8" alt="User Guide">
  </a>
  <a href="https://github.com/Arghya-Banerjee/CullR">
    <img src="https://img.shields.io/badge/STAR%20ON%20GITHUB-1f1f23?style=for-the-badge&logo=github&logoColor=white" alt="Star on GitHub">
  </a>
</p>

<p align="center">
  <small>
    <a href="#screenshots">Screenshots</a> ·
    <a href="#windows-security-warnings">Windows warnings</a> ·
    <a href="#your-first-cull">Quick start</a> ·
    <a href="#formats-and-codecs">Formats</a> ·
    <a href="#xmp-and-lightroom-classic">Lightroom Classic</a> ·
    <a href="#build-from-source">Build from source</a>
  </small>
</p>

<br>

| Zero import | Keyboard-first | Side-by-side Compare | Companion XMP |
| :---: | :---: | :---: | :---: |
| Browse local folders and drives directly where your files already live | Grid, Loupe, ratings, flags, color labels, and undo all on the keyboard | Inspect Select and Candidate frames together with synced 1:1 zoom | Ratings, labels, flags, and metadata stay out of your original image files |

## Screenshots

### Grid View

<p align="center">
  <!-- TODO: Replace with your Grid View screenshot -->
  <img src="docs/assets/screenshot-grid-view.png" alt="CullR Grid View showing a contact sheet of photos, the Folders rail, and rating and flag filters" width="100%">
  <br>
  <sub><b>Grid View (<code>G</code>):</b> Browse folders directly with a fast contact sheet, filter by flags, ratings, color labels, or format, and batch-edit selections right from the keyboard.</sub>
</p>

### Loupe View

<p align="center">
  <!-- TODO: Replace with your Loupe View screenshot -->
  <img src="docs/assets/screenshot-loupe-view.png" alt="CullR Loupe View showing a single frame, filmstrip, RGB histogram, and EXIF metadata inspector" width="100%">
  <br>
  <sub><b>Loupe View (<code>E</code>):</b> Inspect individual frames at Fit or 1:1 zoom alongside the filmstrip, a live RGB/luma histogram, and editable XMP metadata in the Inspector.</sub>
</p>

### Compare View

<p align="center">
  <!-- TODO: Replace with your Compare View screenshot -->
  <img src="docs/assets/screenshot-compare-view.png" alt="CullR Compare View showing Select and Candidate frames side by side with synced zoom" width="100%">
  <br>
  <sub><b>Compare View (<code>C</code>):</b> Place a Select and Candidate frame side by side with optional synced 1:1 zoom to pick the sharpest shot out of near-duplicates.</sub>
</p>

## Download and install

Open [**Releases**](https://github.com/Arghya-Banerjee/CullR/releases) and expand **Assets** for the release you want. Download one package and the matching `SHA256SUMS.txt` from that same release.

| Package | How to use it |
| --- | --- |
| **`Cullr-Setup-x64.exe`** | Run the per-user installer, then launch **Cullr** from Start. Uninstall from **Settings → Apps**. |
| **`Cullr-Portable-x64.zip`** | Choose **Extract All** in Explorer, then run `cullr.exe` from the extracted folder. Preferences, logs, and the optional cache are still stored in your Windows profile. |

Choose one of the named packages above—GitHub’s **Source code** archives contain project files only. If no Windows assets have been published for a version, [build from source](#build-from-source).

CullR targets **Windows 11** and **Windows 10 build 19045 or later** on **x64**. Press <kbd>Win</kbd>+<kbd>R</kbd> and enter `winver` to check your Windows build. See [supported formats](#formats-and-codecs) for the extra Windows codecs required by HEIC, HEIF, and AVIF.

### Windows security warnings

> [!WARNING]
> CullR’s release packaging currently produces **unsigned** binaries. Microsoft Defender SmartScreen may show **Windows protected your PC**, an **Unknown publisher** notice, or a download reputation warning. Verify the release source and checksum before deciding whether to run the file. A matching checksum verifies the download against the published copy—it does not provide a publisher signature or malware assessment. See [Microsoft’s SmartScreen guidance](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation).

In PowerShell, open the folder containing the downloaded package and `SHA256SUMS.txt`, then run:

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\Cullr-Setup-x64.exe
Get-FileHash -Algorithm SHA256 -LiteralPath .\Cullr-Portable-x64.zip
Get-Content -LiteralPath .\SHA256SUMS.txt
```

Compare the full hash with the line for the exact filename. If it differs, discard the download and fetch a fresh copy from Releases. If Windows reports a malware detection, stop and report the exact warning and release version. On a managed PC or a device where Smart App Control blocks launch, follow device policy or ask your administrator. Keep Windows security protections enabled.

## Your first cull

<p align="center">
  <img src="docs/assets/cullr-contact-sheet.jpg" alt="Three example frames from a coastal shoot, including two successive photographs of a gull in flight" width="100%">
  <br>
  <sub>Generated example frames illustrating near-duplicate comparison in CullR.</sub>
</p>

1. **Open a folder.** Press <kbd>Ctrl</kbd>+<kbd>O</kbd> or drop a folder into the window. The Folders rail shows drives along with recent and pinned folders. Turn on **Include Subfolders** when a shoot spans several directories.
2. **Scan in Grid.** Press <kbd>G</kbd> for a contact sheet. Use arrow keys to move, <kbd>Ctrl</kbd>+click to toggle photos, and <kbd>Shift</kbd>+click to select a range. The filmstrip follows the active photo.
3. **Review a burst in Survey.** Select photos in Grid and press <kbd>N</kbd>. Remove and restore contenders, pin a reference, and open the finalists in Compare.
4. **Inspect the finalists.** Press <kbd>E</kbd> for a single frame or <kbd>C</kbd> for two panes. Drop a Filmstrip photo onto either Compare pane. Enable **Sync** to inspect the same detail in both panes, and press <kbd>Z</kbd> to toggle Fit and 1:1.
5. **Mark your keepers.** Press <kbd>P</kbd> to pick, <kbd>X</kbd> to reject, or <kbd>1</kbd>–<kbd>5</kbd> to rate. In Grid, edits apply to the selection. In Loupe, Compare, and Survey, edits apply to the focused photo. **Auto-advance** is available for single-photo culling outside Survey.
6. **Verify and finish.** Combine filters for flags, rating, color, and format, or search file names, titles, captions, and keywords. Confirm **XMP synced** and check for any write-error banner before closing the app or ejecting a drive.

### Shortcuts for a keyboard-led pass

| | Action | Keys |
| :---: | --- | --- |
| ▦ | Grid / Loupe / Compare / Survey | <kbd>G</kbd> / <kbd>E</kbd> / <kbd>C</kbd> / <kbd>N</kbd> |
| ◀ ▶ | Previous / next photo, or move Candidate in Compare | <kbd>←</kbd> / <kbd>→</kbd> |
| ⊕ | Toggle Fit and 1:1 | <kbd>Z</kbd> or <kbd>Space</kbd> |
| ★ | Rate / clear rating | <kbd>1</kbd>–<kbd>5</kbd> / <kbd>0</kbd> |
| ⚑ | Pick / reject / unflag | <kbd>P</kbd> / <kbd>X</kbd> / <kbd>U</kbd> |
| ◆ | Toggle red / yellow / green / blue | <kbd>6</kbd> / <kbd>7</kbd> / <kbd>8</kbd> / <kbd>9</kbd> |
| ↶ | Undo / redo a metadata edit | <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Y</kbd> |

Click the purple label in the toolbar or press <kbd>?</kbd> to view active shortcuts. The [user guide](docs/USER_GUIDE.md#shortcuts) covers Focus Mode, thumbnail sizing, and custom bindings.

The Inspector shows a read-only RGB and luma histogram alongside EXIF details (camera, lens, exposure, capture time). Edit title, caption, creator, copyright, and keywords directly—Grid selections support batch edits. Use your photo editor for exposure changes, cropping, or RAW development.

## Before working on originals

> [!IMPORTANT]
> Keep a backup of the photos **and their existing sidecars**. For your first run, test on a writable folder containing copies from your own camera. Confirm that ratings survive reopening the folder and verify the handoff in your other software before culling an entire shoot.

- **Metadata edits update XMP files.** CullR leaves image contents untouched when you rate, label, flag, or edit library metadata. It updates only the relevant fields in the current sidecar and is designed to preserve unrelated third-party metadata. Avoid editing the same fields in two apps at once.
- **Same folder and stem means shared metadata.** `DSC_0042.NEF` and `DSC_0042.JPG` share `DSC_0042.xmp`. Turning **Group RAW + JPEG** off changes how files are displayed, not how they share their sidecar.
- **Read-only and disconnected drives can interrupt saving.** Locked SD cards and read-only folders can still be browsed, but edits may remain in memory. Check the status bar and any error banner before removing the drive. If you see **Unsaved XMP changes** when closing, restore access and choose **Retry**. **Quit anyway** discards writes that could not be saved.
- **Rejecting and moving are separate actions.** <kbd>X</kbd> marks a reject. <kbd>Delete</kbd> opens a confirmation to move the selected photo or photos. Eligible fixed drives offer the Recycle Bin; removable and network volumes offer a `_Rejected` folder. Review the confirmation for companions and sidecars included in the move. Recover moved files via the Recycle Bin or Explorer. CullR’s undo history covers metadata edits only.

## Formats and codecs

| Family | Supported extensions and requirements |
| --- | --- |
| **Camera RAW** | ARW, CR3, CR2, NEF, NRW, RAF, RW2, ORF, DNG, PEF, SRW |
| **Raster** | JPG, JPEG, PNG, WebP, TIF, TIFF, BMP |
| **HEIC / HEIF** | Microsoft **HEIF Image Extensions** and **HEVC Video Extensions** |
| **AVIF** | Microsoft **AV1 Video Extension** |

RAW support varies by camera and file variant. CullR uses the embedded preview when it is large enough for the requested view and can decode the RAW for more detail. Damaged or unsupported files may display a decode placeholder. For HEIF-family errors, verify the Windows extensions above. See the [compatibility notes](docs/COMPATIBILITY.md) for current testing scope.

## XMP and Lightroom Classic

CullR writes `<basename>.xmp` beside the photo. Keep that sidecar with the photo when backing up, renaming, or moving the shoot.

| Workflow | What to expect |
| --- | --- |
| **Proprietary RAW** | Ratings, default color-label names, titles, captions, and keywords are intended to carry through the XMP sidecar. Test with copies from your camera and verify after importing or reading metadata in Lightroom Classic. |
| **JPEG, TIFF, PNG, DNG, and HEIC** | Lightroom Classic generally reads embedded metadata for these formats. Expect CullR’s edits to remain in the companion sidecars. |
| **Pick / reject flags** | Stored in CullR’s own XMP namespace. Use stars or standard color labels for marks you want carried over to Lightroom Classic. |
| **Custom Lightroom label sets** | CullR writes default English label names. Confirm the receiving label set maps those names to the colors you expect. |

> [!NOTE]
> The maintainer has manually verified opening and viewing photos, star ratings, and color labels in CullR. Lightroom Classic handoff remains unverified end to end. Manual checks cover the sample files used, with broader camera, codec, and installer coverage still pending. [Compatibility and verification details](docs/COMPATIBILITY.md)

## Troubleshooting and local files

| If you see | What to check |
| --- | --- |
| Photos are missing from a folder | Clear active filters and search. Check **Include Subfolders** and file extensions. Reconnect the source volume if it was unplugged. |
| A HEIC or AVIF frame fails to decode | Confirm the required Windows codecs are installed. If it still fails, report the camera or source app, extension, and exact error message. |
| A rating disappears after reopening | Look for an XMP write error or read-only banner. Check that the same-stem sidecar exists in the source folder and that CullR has write permission. |
| CullR fails to open or install | Note the exact Windows prompt, package type, Windows build, and release version. For startup errors after launch, check the log file below. |

| Stored data | Windows path |
| --- | --- |
| Layout, preferences, recent folders, and custom shortcuts | `%APPDATA%\Cullr\config.toml` |
| Optional thumbnail cache | `%LOCALAPPDATA%\Cullr\cache\thumbs.sqlite3` |
| Release log | `%LOCALAPPDATA%\Cullr\logs\cullr.log` |
| Culling decisions and library metadata | Companion `.xmp` files in your photo folders |

Close CullR before editing `config.toml`. To report a bug, open an issue in [**Issues**](https://github.com/Arghya-Banerjee/CullR/issues) with reproduction steps, relevant log lines, and a screenshot if helpful. Review logs for private file paths and share sample photos only when you have permission. Follow the [security reporting instructions](SECURITY.md) for vulnerabilities.

## Build from source

On Windows x64, install [Rust via rustup](https://rustup.rs/) and Visual Studio 2022 Build Tools with **Desktop development with C++** and a Windows SDK. From the repository root:

```powershell
cargo build --release -p cullr-app
.\target\release\cullr.exe
```

If the build cannot find `rc.exe`, use **Developer PowerShell for Visual Studio** or set `CULLR_RC` to the absolute path of the Windows SDK resource compiler. For packaging and releases, see the [release guide](docs/RELEASING.md).

## Project links

- [User guide](docs/USER_GUIDE.md) — workspace, shortcuts, and configuration
- [Compatibility](docs/COMPATIBILITY.md) & [Windows QA](docs/QA.md) — format support and hands-on checks
- [Architecture](ARCHITECTURE.md) & [contributing](CONTRIBUTING.md) — working on the Rust workspace
- [Changelog](CHANGELOG.md) & [GitHub Pages guide](docs/PAGES.md) — release history and site publishing

<br>

<p align="center">
  <img src="crates/cullr-app/assets/cullr.png" alt="CullR aperture icon" width="48">
</p>

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at your option.