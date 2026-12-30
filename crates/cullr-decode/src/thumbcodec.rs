//! JPEG storage for opaque display thumbnails.

use image::{ExtendedColorType, codecs::jpeg::JpegEncoder};

use crate::{
    DecodeError, DecodeQuality, DecodedImage, PixelSource, Result, Target, jpeg, pipeline::finish,
    rgba_len,
};

/// Encodes a premultiplied thumbnail composited on the viewer matte.
pub fn encode_thumb_jpeg(image: &DecodedImage, quality: u8) -> Result<Vec<u8>> {
    let len = rgba_len(image.width, image.height)?;
    if image.pixels.len() != len {
        return Err(DecodeError::Corrupt(
            "incorrect thumbnail buffer length".into(),
        ));
    }
    let mut opaque = Vec::with_capacity(len / 4 * 3);
    for pixel in image.pixels.as_chunks::<4>().0 {
        let matte = ((255 - u16::from(pixel[3])) * 0x12 + 127) / 255;
        opaque.extend(
            pixel[..3]
                .iter()
                .map(|&channel| channel.saturating_add(matte as u8)),
        );
    }
    let mut output = Vec::new();
    JpegEncoder::new_with_quality(&mut output, quality.clamp(1, 100))
        .encode(&opaque, image.width, image.height, ExtendedColorType::Rgb8)
        .map_err(|error| DecodeError::Corrupt(error.to_string()))?;
    Ok(output)
}

/// Decodes a JPEG thumbnail stored in the disk cache.
pub fn decode_thumb_jpeg(bytes: &[u8]) -> Result<DecodedImage> {
    decode_thumb_jpeg_at(bytes, Target::Full)
}

/// Decodes a JPEG cache entry fitted to a requested size.
pub fn decode_thumb_jpeg_at(bytes: &[u8], target: Target) -> Result<DecodedImage> {
    let frame = jpeg::decode(bytes, target)?;
    finish(frame, target, PixelSource::Raster, DecodeQuality::Final)
}
