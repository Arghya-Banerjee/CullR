//! Aspect-preserving convolution with thread-local scratch reuse.

use std::cell::RefCell;

use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer, images::Image};

use crate::{DecodeError, Result, RgbaBuffer, Target, rgba_len};

thread_local! {
    static RESIZER: RefCell<Resizer> = RefCell::new(Resizer::new());
}

pub(crate) fn fit((width, height): (u32, u32), target: Target) -> (u32, u32) {
    let max = width.max(height);
    let Target::LongEdge(edge) = target else {
        return (width, height);
    };
    let edge = edge.max(1);
    if max <= edge {
        return (width, height);
    }
    let scale = |dim| {
        ((u64::from(dim) * u64::from(edge) + u64::from(max) / 2) / u64::from(max)).max(1) as u32
    };
    (scale(width), scale(height))
}

pub(crate) fn resize(
    pixels: Vec<u8>,
    dimensions: (u32, u32),
    target: Target,
) -> Result<RgbaBuffer> {
    let (width, height) = dimensions;
    if pixels.len() != rgba_len(width, height)? {
        return Err(DecodeError::Corrupt("incorrect pixel buffer length".into()));
    }
    let fitted = fit(dimensions, target);
    if dimensions == fitted {
        return Ok((pixels, fitted));
    }
    let alpha = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .any(|pixel| pixel[3] != 255);
    let src = Image::from_vec_u8(width, height, pixels, PixelType::U8x4)
        .map_err(|error| DecodeError::corrupt(&error))?;
    let mut dst = Image::new(fitted.0, fitted.1, PixelType::U8x4);
    let filter = if matches!(target, Target::LongEdge(0..=1024)) {
        FilterType::Bilinear
    } else {
        FilterType::Lanczos3
    };
    let options = ResizeOptions::new()
        .resize_alg(ResizeAlg::Convolution(filter))
        .use_alpha(alpha);
    RESIZER
        .with(|resizer| resizer.borrow_mut().resize(&src, &mut dst, &options))
        .map_err(|error| DecodeError::corrupt(&error))?;
    Ok((dst.into_vec(), fitted))
}

/// Multiplies straight RGB samples by alpha after display color conversion.
pub(crate) fn premultiply(pixels: &mut [u8]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        if alpha < 255 {
            for channel in &mut pixel[..3] {
                *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_without_upscaling() {
        assert_eq!(fit((64, 48), Target::LongEdge(128)), (64, 48));
        assert_eq!(fit((4000, 6000), Target::LongEdge(512)), (341, 512));
        let (pixels, size) =
            resize(vec![255; 64 * 48 * 4], (64, 48), Target::LongEdge(32)).unwrap();
        assert_eq!(size, (32, 24));
        assert_eq!(pixels.len(), 32 * 24 * 4);
    }
}
