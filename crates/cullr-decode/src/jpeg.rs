//! Full and reduced-IDCT JPEG decode paths.

use std::io::Cursor;

use jpeg_decoder::{Decoder, PixelFormat};
use zune_jpeg::{
    JpegDecoder,
    zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions},
};

use crate::{DecodeError, Result, RgbaBuffer, Target, exif, pipeline::Frame, rgba_len};

pub(crate) fn decode(bytes: &[u8], target: Target) -> Result<Frame> {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    decoder
        .decode_headers()
        .map_err(|error| DecodeError::corrupt(&error))?;
    let info = decoder
        .info()
        .ok_or_else(|| DecodeError::Corrupt("missing jpeg dimensions".into()))?;
    let dims = (u32::from(info.width), u32::from(info.height));
    rgba_len(dims.0, dims.1)?;
    let metadata = exif::container_exif(bytes);
    let orientation = metadata.as_ref().and_then(exif::orientation).unwrap_or(1);
    let adobe_rgb = metadata.as_ref().is_some_and(exif::adobe_rgb);
    let icc = decoder.icc_profile();
    let scaled = match target {
        Target::LongEdge(edge) if dims.0.max(dims.1) >= edge.max(1).saturating_mul(2) => {
            let wanted = crate::resize::fit(dims, target);
            match scaled(bytes, wanted) {
                Ok(frame) => Some(frame),
                Err(error) => {
                    tracing::debug!(%error, "scaled jpeg decode failed");
                    None
                }
            }
        }
        _ => None,
    };
    let (pixels, decoded_dims) = match scaled {
        Some(scaled) => scaled,
        None => {
            let pixels = decoder
                .decode()
                .map_err(|error| DecodeError::corrupt(&error))?;
            if pixels.len() != rgba_len(dims.0, dims.1)? {
                return Err(DecodeError::Corrupt("jpeg output is not rgba".into()));
            }
            (pixels, dims)
        }
    };
    Ok(Frame {
        pixels,
        dims: decoded_dims,
        source_dims: dims,
        orientation,
        icc,
        adobe_rgb,
    })
}

fn scaled(bytes: &[u8], (width, height): (u32, u32)) -> Result<RgbaBuffer> {
    let mut decoder = Decoder::new(Cursor::new(bytes));
    let width = u16::try_from(width).map_err(|error| DecodeError::corrupt(&error))?;
    let height = u16::try_from(height).map_err(|error| DecodeError::corrupt(&error))?;
    decoder
        .scale(width, height)
        .map_err(|error| DecodeError::corrupt(&error))?;
    let bytes = decoder
        .decode()
        .map_err(|error| DecodeError::corrupt(&error))?;
    let info = decoder
        .info()
        .ok_or_else(|| DecodeError::Corrupt("missing scaled jpeg dimensions".into()))?;
    let dims = (u32::from(info.width), u32::from(info.height));
    let len = rgba_len(dims.0, dims.1)?;
    let mut rgba = Vec::with_capacity(len);
    match info.pixel_format {
        PixelFormat::RGB24 => {
            for pixel in bytes.as_chunks::<3>().0 {
                rgba.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
            }
        }
        PixelFormat::L8 => {
            for channel in bytes {
                rgba.extend_from_slice(&[channel, channel, channel, 255]);
            }
        }
        _ => return Err(DecodeError::Unsupported("reduced jpeg color format")),
    }
    if rgba.len() != len {
        return Err(DecodeError::Corrupt("invalid scaled jpeg buffer".into()));
    }
    Ok((rgba, dims))
}
