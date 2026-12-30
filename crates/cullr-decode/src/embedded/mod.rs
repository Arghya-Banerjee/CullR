//! RAW preview ranges and size-based selection.

use std::path::Path;

use cullr_core::{FileFormat, RawKind};

use crate::{DecodeError, Result, Target, io::RangeFile};

pub(crate) mod cr3;
mod jpeg_probe;
pub(crate) use jpeg_probe::dimensions as jpeg_dimensions;
mod tiff;

/// Role of the embedded JPEG in its container.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PreviewKind {
    /// Camera preview for display.
    Preview,
    /// Small camera thumbnail.
    Thumbnail,
}

/// Validated embedded JPEG byte range and dimensions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EmbeddedJpeg {
    /// Start of the JPEG in the source file.
    pub offset: u64,
    /// JPEG length in bytes.
    pub len: u64,
    /// Encoded width.
    pub width: u32,
    /// Encoded height.
    pub height: u32,
    /// Container role.
    pub kind: PreviewKind,
}

/// Candidates discovered without decoding pixel data.
#[derive(Clone, Debug, Default)]
pub struct EmbeddedPreviews {
    /// Available JPEGs.
    pub jpegs: Vec<EmbeddedJpeg>,
    /// Authoritative orientation, when the container supplies one.
    pub orientation: Option<u16>,
    /// Full source dimensions when cheaply available.
    pub dimensions: Option<(u32, u32)>,
}

type Candidate = (u64, u64, PreviewKind);

/// Lists embedded previews for a supported RAW file.
pub fn locate_embedded(path: &Path, format: FileFormat) -> Result<EmbeddedPreviews> {
    let file = RangeFile::open(path)?;
    let header = file.header()?;
    locate(&file, &header, crate::sniff::format(&header, format))
}

pub(crate) fn locate(
    file: &RangeFile,
    header: &[u8],
    format: FileFormat,
) -> Result<EmbeddedPreviews> {
    let (mut result, ranges) = match format {
        FileFormat::Raw(RawKind::Cr3) => cr3::locate(file)?,
        FileFormat::Raw(RawKind::Raf) => {
            let offset = big32(header, 84)
                .ok_or_else(|| DecodeError::Corrupt("truncated raf header".into()))?;
            let len = big32(header, 88)
                .ok_or_else(|| DecodeError::Corrupt("truncated raf header".into()))?;
            (
                EmbeddedPreviews::default(),
                vec![(u64::from(offset), u64::from(len), PreviewKind::Preview)],
            )
        }
        FileFormat::Raw(RawKind::Orf) => return Ok(EmbeddedPreviews::default()),
        FileFormat::Raw(_) => tiff::locate(file, header)?,
        _ => return Ok(EmbeddedPreviews::default()),
    };
    for (offset, len, kind) in ranges {
        if let Ok((width, height)) = jpeg_probe::dimensions(file, offset, len) {
            let candidate = EmbeddedJpeg {
                offset,
                len,
                width,
                height,
                kind,
            };
            if !result
                .jpegs
                .iter()
                .any(|jpeg| jpeg.offset == offset && jpeg.len == len)
            {
                result.jpegs.push(candidate);
            }
        }
    }
    Ok(result)
}

pub(crate) fn select(
    previews: &EmbeddedPreviews,
    target: Target,
    ratio: f32,
) -> Option<EmbeddedJpeg> {
    let candidates = &previews.jpegs;
    let long_edge = |preview: &EmbeddedJpeg| preview.width.max(preview.height);
    if let Target::LongEdge(edge) = target {
        let floor = f64::from(edge) * f64::from(ratio);
        if let Some(preview) = candidates
            .iter()
            .filter(|preview| f64::from(long_edge(preview)) >= floor)
            .min_by_key(|preview| long_edge(preview))
        {
            return Some(*preview);
        }
    }
    candidates
        .iter()
        .max_by_key(|preview| long_edge(preview))
        .copied()
}

fn big32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(
        bytes.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}
