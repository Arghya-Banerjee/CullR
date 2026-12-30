//! Dispatch an image by its signature when extensions disagree.

use cullr_core::{FileFormat, RawKind};

pub(crate) fn format(header: &[u8], extension: FileFormat) -> FileFormat {
    let detected = detect(header, extension).unwrap_or(extension);
    if detected != extension {
        tracing::debug!(
            ?extension,
            ?detected,
            "file signature differs from extension"
        );
    }
    detected
}

fn detect(header: &[u8], extension: FileFormat) -> Option<FileFormat> {
    let format = if header.starts_with(b"\xff\xd8\xff") {
        FileFormat::Jpeg
    } else if header.starts_with(b"\x89PNG\r\n\x1a\n") {
        FileFormat::Png
    } else if header.starts_with(b"RIFF") && header.get(8..12) == Some(b"WEBP") {
        FileFormat::Webp
    } else if header.starts_with(b"BM") {
        FileFormat::Bmp
    } else if header.starts_with(b"FUJIFILMCCD-RAW") {
        FileFormat::Raw(RawKind::Raf)
    } else if header.starts_with(b"IIU\0") {
        FileFormat::Raw(RawKind::Rw2)
    } else if [b"IIRO", b"IIRS", b"MMOR"]
        .iter()
        .any(|tag| header.starts_with(*tag))
    {
        FileFormat::Raw(RawKind::Orf)
    } else if header.starts_with(b"II*\0") || header.starts_with(b"MM\0*") {
        match extension {
            FileFormat::Raw(kind)
                if !matches!(kind, RawKind::Cr3 | RawKind::Raf | RawKind::Rw2) =>
            {
                extension
            }
            _ => FileFormat::Tiff,
        }
    } else if header.get(4..8) == Some(b"ftyp") {
        return brands(header);
    } else {
        return None;
    };
    Some(format)
}

fn brands(header: &[u8]) -> Option<FileFormat> {
    let size = usize::try_from(u32::from_be_bytes(header.get(..4)?.try_into().ok()?)).ok()?;
    let major = header.get(8..12)?;
    let (compatible, _) = header
        .get(16..size.min(header.len()))
        .unwrap_or_default()
        .as_chunks::<4>();
    let has = |brand: &[u8; 4]| major == brand || compatible.contains(brand);
    if has(b"crx ") {
        Some(FileFormat::Raw(RawKind::Cr3))
    } else if has(b"avif") || has(b"avis") {
        Some(FileFormat::Avif)
    } else if has(b"heic") || has(b"heix") || has(b"hevc") {
        Some(FileFormat::Heic)
    } else if has(b"mif1") || has(b"msf1") {
        Some(FileFormat::Heif)
    } else {
        None
    }
}
