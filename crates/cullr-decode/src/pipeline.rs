//! Decode routing and ordered pixel transforms.

use std::path::Path;

use cullr_core::FileFormat;

use crate::{
    DecodeError, DecodeOptions, DecodeQuality, DecodedImage, PixelSource, Result, Target, color,
    embedded::{self, PreviewKind},
    exif,
    io::RangeFile,
    jpeg, orient, raster, raw, resize, sniff,
};

pub(crate) struct Frame {
    pub(crate) pixels: Vec<u8>,
    pub(crate) dims: (u32, u32),
    pub(crate) source_dims: (u32, u32),
    pub(crate) orientation: u16,
    pub(crate) icc: Option<Vec<u8>>,
    pub(crate) adobe_rgb: bool,
}

/// Decodes a photo to the requested size, using camera previews when available.
pub fn decode(
    path: &Path,
    format: FileFormat,
    target: Target,
    options: &DecodeOptions,
) -> Result<DecodedImage> {
    let _span = tracing::debug_span!("decode", path = %path.display(), ?target).entered();
    let file = RangeFile::open(path)?;
    let header = tracing::debug_span!("header").in_scope(|| file.header())?;
    match sniff::format(&header, format) {
        format @ FileFormat::Raw(_) => decode_raw(path, &file, &header, (format, target), options),
        FileFormat::Jpeg => {
            let bytes = tracing::debug_span!("jpeg_read").in_scope(|| file.read(0, file.len))?;
            let frame =
                tracing::debug_span!("jpeg_decode").in_scope(|| jpeg::decode(&bytes, target))?;
            finish(frame, target, PixelSource::Raster, DecodeQuality::Final)
        }
        format @ (FileFormat::Heic | FileFormat::Heif | FileFormat::Avif) => {
            decode_wic(path, format, target)
        }
        format => {
            let frame =
                tracing::debug_span!("raster_decode").in_scope(|| raster::decode(path, format))?;
            finish(frame, target, PixelSource::Raster, DecodeQuality::Final)
        }
    }
}

/// Develops the original RAW pixels for a second-stage decode.
pub fn develop_raw(path: &Path, format: FileFormat, target: Target) -> Result<DecodedImage> {
    if !format.is_raw() {
        return Err(DecodeError::Unsupported(
            "raw development requires a raw file",
        ));
    }
    let file = RangeFile::open(path)?;
    let mut frame = tracing::debug_span!("raw_develop").in_scope(|| raw::develop(path))?;
    if let Some(orientation) = exif::path_orientation(&file, format) {
        frame.orientation = orientation;
    }
    finish(frame, target, PixelSource::RawDevelop, DecodeQuality::Final)
}

fn decode_raw(
    path: &Path,
    file: &RangeFile,
    header: &[u8],
    (format, target): (FileFormat, Target),
    options: &DecodeOptions,
) -> Result<DecodedImage> {
    let ratio = if options.min_preview_ratio.is_finite() {
        options.min_preview_ratio.clamp(0.0, 1.0)
    } else {
        DecodeOptions::default().min_preview_ratio
    };
    let previews = tracing::debug_span!("raw_locate")
        .in_scope(|| embedded::locate(file, header, format))
        .unwrap_or_else(|error| {
            tracing::debug!(%error, "raw preview locator did not find a valid directory");
            embedded::EmbeddedPreviews::default()
        });
    if let Some(candidate) = embedded::select(&previews, target, ratio) {
        let result = tracing::debug_span!("preview_read")
            .in_scope(|| file.read(candidate.offset, candidate.len))
            .and_then(|bytes| {
                tracing::debug_span!("preview_decode").in_scope(|| jpeg::decode(&bytes, target))
            });
        match result {
            Ok(mut frame) => {
                frame.orientation = previews.orientation.unwrap_or(frame.orientation);
                let kind = match candidate.kind {
                    PreviewKind::Preview => PixelSource::EmbeddedPreview,
                    PreviewKind::Thumbnail => PixelSource::EmbeddedThumbnail,
                };
                let quality = preview_quality(
                    frame.source_dims,
                    previews.dimensions,
                    target,
                    ratio,
                    options.allow_raw_develop,
                );
                frame.source_dims = previews.dimensions.unwrap_or(frame.source_dims);
                return finish(frame, target, kind, quality);
            }
            Err(error) => tracing::debug!(%error, "embedded jpeg decode failed"),
        }
    }
    if let Ok((mut frame, kind)) = raw::preview(path, target, ratio) {
        frame.orientation = previews
            .orientation
            .or_else(|| exif::path_orientation(file, format))
            .unwrap_or(1);
        let quality = preview_quality(
            frame.source_dims,
            previews.dimensions,
            target,
            ratio,
            options.allow_raw_develop,
        );
        frame.source_dims = previews.dimensions.unwrap_or(frame.source_dims);
        return finish(frame, target, kind, quality);
    }
    if options.allow_raw_develop {
        develop_raw(path, format, target)
    } else {
        Err(DecodeError::NoPreview)
    }
}

fn preview_quality(
    preview: (u32, u32),
    source: Option<(u32, u32)>,
    target: Target,
    ratio: f32,
    allow_develop: bool,
) -> DecodeQuality {
    let edge = preview.0.max(preview.1);
    let enough = match target {
        Target::LongEdge(wanted) => {
            let wanted = source.map_or(wanted, |(w, h)| wanted.min(w.max(h)));
            f64::from(edge) >= f64::from(wanted) * f64::from(ratio)
        }
        Target::Full => source.is_some_and(|(w, h)| edge >= w.max(h)),
    };
    if allow_develop && !enough {
        DecodeQuality::Provisional
    } else {
        DecodeQuality::Final
    }
}

#[cfg(windows)]
fn decode_wic(path: &Path, format: FileFormat, target: Target) -> Result<DecodedImage> {
    let frame = crate::wic::decode(path, format, target)?;
    finish(frame, target, PixelSource::Wic, DecodeQuality::Final)
}

#[cfg(not(windows))]
fn decode_wic(_path: &Path, _format: FileFormat, _target: Target) -> Result<DecodedImage> {
    Err(DecodeError::Unsupported(
        "HEIF and AVIF decoding requires Windows Imaging Component",
    ))
}

pub(crate) fn finish(
    frame: Frame,
    target: Target,
    source: PixelSource,
    quality: DecodeQuality,
) -> Result<DecodedImage> {
    let (pixels, dims) = tracing::debug_span!("resize")
        .in_scope(|| resize::resize(frame.pixels, frame.dims, target))?;
    let mut pixels = tracing::debug_span!("orient")
        .in_scope(|| orient::apply(pixels, dims, frame.orientation))?;
    let (width, height) = orient::dimensions(dims, frame.orientation);
    tracing::debug_span!("color").in_scope(|| {
        color::to_srgb(&mut pixels, frame.icc.as_deref(), frame.adobe_rgb);
        resize::premultiply(&mut pixels);
    });
    Ok(DecodedImage {
        width,
        height,
        pixels,
        source,
        source_dims: orient::dimensions(frame.source_dims, frame.orientation),
        quality,
    })
}
