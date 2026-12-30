<p align="center">
  <img src="docs/assets/cullr-banner.jpg" alt="Cullr — RAW photo culling for Windows" width="100%">
</p>

<p align="center">
  <a href="#get-cullr">Download</a> ·
  <a href="#your-first-cull">Quick start</a> ·
  <a href="docs/USER_GUIDE.md">User guide</a> ·
  <a href="CONTRIBUTING.md">Contribute</a>
</p>

# Cullr user guide

**Open a shoot, compare the close calls, and mark the keepers.** Cullr is a native Windows photo reviewer built in Rust. Browse photos where they already live, including an SD card or external drive, and save your decisions in XMP sidecars alongside the originals.

## Get Cullr

Open this repository’s **Releases** page and choose a Windows x64 download.

| Download | What to do |
| --- | --- |
| **Cullr-Setup-x64.exe** | Run the installer, then open Cullr from Start. |
| **Cullr-Portable-x64.zip** | Extract the ZIP and run `cullr.exe` from the extracted folder. No installation required. |

Windows 10 build 19045 or later, or Windows 11, on x64. If release downloads are unavailable, [build from source](#build-from-source).

## Your first cull

1. **Open a folder.** Press <kbd>Ctrl</kbd>+<kbd>O</kbd> or drag a folder onto Cullr. Enable **Group RAW + JPEG** to review same-stem pairs together.
2. **Review the frames.** Use <kbd>G</kbd> for the contact sheet, <kbd>E</kbd> for the Loupe, or <kbd>C</kbd> for side-by-side Compare. Press <kbd>Z</kbd> to toggle Fit and 1:1.
3. **Make your picks.** Press <kbd>P</kbd> to pick, <kbd>X</kbd> to reject, or <kbd>1</kbd>–<kbd>5</kbd> to rate. Enable **Auto-advance** for a keyboard-led pass. Use filters to narrow the grid to your keepers.

| In the workspace | What you can do |
| --- | --- |
| **Review** | Browse a virtualized grid and filmstrip, zoom into a single photo, or link zoom and pan across two Compare panes. |
| **Cull** | Set ratings, flags and color labels on one photo or a selection, with undo and redo for metadata edits. |
| **Organize** | Search file names, titles, captions and keywords. Combine filters and sort by capture time, rating, and more. |
| **Inspect** | Read camera and lens details, exposure settings and an RGB/luma histogram. |

Press <kbd>?</kbd> for your active shortcuts. The [user guide](docs/USER_GUIDE.md) covers all shortcuts, configuration, and safe moves.

## Formats and XMP

| Format | Extensions |
| --- | --- |
| Camera RAW | ARW, CR3, CR2, NEF, NRW, RAF, RW2, ORF, DNG, PEF, SRW |
| Raster | JPEG, PNG, WebP, TIFF, BMP |
| HEIF family | HEIC, HEIF, AVIF, with the appropriate [Windows image extensions](docs/USER_GUIDE.md#windows-requirements-and-troubleshooting) |

Cullr saves metadata to `<basename>.xmp` beside the photo and preserves existing Camera Raw settings. Lightroom Classic can read ratings, standard color labels, titles, captions and keywords from supported proprietary RAW sidecars. Lightroom reads embedded metadata for many other formats, while Cullr saves metadata to sidecars for all formats. Pick and reject flags stay in Cullr’s XMP namespace.

## Build from source

Use [rustup](https://rustup.rs/) and Visual Studio 2022 Build Tools with **Desktop development with C++** and a Windows SDK. On Windows x64, run these commands from the repository root.

```powershell
cargo build --release -p cullr-app
.\target\release\cullr.exe
```

The [architecture map](ARCHITECTURE.md) covers the workspace crates. See the [contribution guide](CONTRIBUTING.md) for development checks and the [release guide](RELEASING.md) for building the installer and publishing both packages.

## License

Dual-licensed under [MIT](../LICENSE-MIT) or [Apache 2.0](../LICENSE-APACHE), at your option.
