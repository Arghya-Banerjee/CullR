//! Isolate RAW fallback and demosaicing calls behind a small adapter.

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
};

use rawler::{decoders::RawDecodeParams, imgop::develop::RawDevelop, rawsource::RawSource};

use crate::{DecodeError, PixelSource, Result, Target, pipeline::Frame, raster::frame_from_image};

pub(crate) fn preview(path: &Path, target: Target, ratio: f32) -> Result<(Frame, PixelSource)> {
    guarded(|| {
        let source = RawSource::new(path).map_err(|error| DecodeError::corrupt(&error))?;
        let decoder = rawler::get_decoder(&source).map_err(|error| DecodeError::corrupt(&error))?;
        let params = RawDecodeParams::default();
        let mut best = None;
        let order = match target {
            Target::Full => [0, 1, 2],
            Target::LongEdge(_) => [2, 1, 0],
        };
        for kind in order {
            let image = match kind {
                0 => decoder.full_image(&source, &params),
                1 => decoder.preview_image(&source, &params),
                _ => decoder.thumbnail_image(&source, &params),
            };
            let Ok(Some(image)) = image else { continue };
            let edge = image.width().max(image.height());
            let pixel_source = if kind == 2 {
                PixelSource::EmbeddedThumbnail
            } else {
                PixelSource::EmbeddedPreview
            };
            if matches!(target, Target::Full)
                || matches!(target, Target::LongEdge(wanted) if f64::from(edge) >= f64::from(wanted) * f64::from(ratio))
            {
                return Ok((frame_from_image(image, 1, None), pixel_source));
            }
            if best
                .as_ref()
                .is_none_or(|(previous, _, _)| edge > *previous)
            {
                best = Some((edge, image, pixel_source));
            }
        }
        best.map(|(_, image, source)| (frame_from_image(image, 1, None), source))
            .ok_or(DecodeError::NoPreview)
    })
}

pub(crate) fn develop(path: &Path) -> Result<Frame> {
    guarded(|| {
        let source = RawSource::new(path).map_err(|error| DecodeError::corrupt(&error))?;
        let decoder = rawler::get_decoder(&source).map_err(|error| DecodeError::corrupt(&error))?;
        let raw = decoder
            .raw_image(&source, &RawDecodeParams::default(), false)
            .map_err(|error| DecodeError::corrupt(&error))?;
        let image = RawDevelop::default()
            .develop_intermediate(&raw)
            .map_err(|error| DecodeError::corrupt(&error))?
            .to_dynamic_image()
            .ok_or(DecodeError::Unsupported("developed raw pixel layout"))?;
        Ok(frame_from_image(image, raw.orientation.to_u16(), None))
    })
}

fn guarded<T>(decode: impl FnOnce() -> Result<T>) -> Result<T> {
    catch_unwind(AssertUnwindSafe(decode))
        .map_err(|_| DecodeError::Corrupt("raw decoder rejected the source".into()))?
}
