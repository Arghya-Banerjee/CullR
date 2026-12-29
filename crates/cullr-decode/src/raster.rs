//! Standalone PNG, TIFF, WebP and BMP decoding.

use std::{fs::File, io::BufReader, path::Path};

use cullr_core::FileFormat;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};

use crate::{DecodeError, Result, pipeline::Frame, rgba_len};

pub(crate) fn decode(path: &Path, format: FileFormat) -> Result<Frame> {
    let format = match format {
        FileFormat::Png => ImageFormat::Png,
        FileFormat::Webp => ImageFormat::WebP,
        FileFormat::Tiff => ImageFormat::Tiff,
        FileFormat::Bmp => ImageFormat::Bmp,
        _ => return Err(DecodeError::Unsupported("raster codec")),
    };
    let reader = ImageReader::with_format(BufReader::new(File::open(path)?), format);
    let mut decoder = reader.into_decoder().map_err(corrupt)?;
    let dimensions = decoder.dimensions();
    rgba_len(dimensions.0, dimensions.1)?;
    let icc = decoder.icc_profile().map_err(corrupt)?;
    let orientation = decoder.orientation().map_err(corrupt)?.to_exif();
    let image = DynamicImage::from_decoder(decoder).map_err(corrupt)?;
    Ok(frame_from_image(image, u16::from(orientation), icc))
}

pub(crate) fn frame_from_image(image: DynamicImage, orientation: u16, icc: Option<Vec<u8>>) -> Frame {
    let dims = (image.width(), image.height());
    Frame { pixels: image.into_rgba8().into_raw(), dims, source_dims: dims, orientation, icc, adobe_rgb: false }
}

fn corrupt(error: impl ToString) -> DecodeError {
    DecodeError::Corrupt(error.to_string())
}
