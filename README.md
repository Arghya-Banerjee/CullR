# Cullr

Cullr is a Windows photo viewer for reviewing and culling RAW and raster photos with XMP sidecars.

**Status** — pre-alpha. Open a folder to review photos in Grid and Loupe, then use stars, flags and color labels to cull. Ratings and labels are saved to companion XMP sidecars.

## Planned features

- Browse local and removable drives directly from the folder panel.
- Review photos in Grid, Loupe and Compare with a shared Filmstrip.
- Load embedded RAW previews first and prefetch nearby photos.
- Rate, flag and color-label photos with keyboard shortcuts and optional auto-advance.
- Filter and search the current shoot by file or library metadata.
- Edit titles, captions and keywords in companion XMP sidecars.
- Move selected photos and their companions to the Recycle Bin or a `_Rejected` folder.

## Supported formats

- RAW — ARW, CR3, CR2, NEF, NRW, RAF, RW2, ORF, DNG, PEF, SRW
- Raster — JPG/JPEG, PNG, WebP, TIF/TIFF, BMP
- HEIF family — HEIC, HEIF, AVIF

Lightroom reads Cullr's sidecar metadata for proprietary RAW formats. For JPEG, TIFF, PNG, DNG and HEIC, Lightroom generally reads embedded metadata, while Cullr saves its edits in sidecars. Pick and reject flags are specific to Cullr.

## Windows requirements

- Windows 10 build 19045 or later, or Windows 11, on x64.
- HEIC/HEIF decoding requires Microsoft's HEIF Image Extensions and HEVC Video Extensions.
- AVIF decoding requires Microsoft's AV1 Video Extension.

## Build from source

Install rustup and Visual Studio 2022 Build Tools with the **Desktop development with C++** workload. From PowerShell at the repository root, run:

```powershell
cargo run --release
```

## License

Licensed under either the [MIT license](LICENSE-MIT) or the [Apache License, Version 2.0](LICENSE-APACHE) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in Cullr by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
