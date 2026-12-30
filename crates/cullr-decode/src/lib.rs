//! Bounded photo decoding, metadata extraction and pixel processing.
//!
//! Callers own scheduling and caches. Reusable codec state is local to the caller's thread.

use std::io as std_io;

mod color;
mod embedded;
mod exif;
mod histogram;
mod io;
mod jpeg;
mod orient;
mod pipeline;
mod raster;
mod raw;
mod resize;
mod sniff;
mod thumbcodec;
#[cfg(windows)]
mod wic;

pub use embedded::{EmbeddedJpeg, EmbeddedPreviews, PreviewKind, locate_embedded};
pub use exif::read_exif;
pub use histogram::{Histogram, histogram};
pub use pipeline::{decode, develop_raw};
pub use thumbcodec::{decode_thumb_jpeg, decode_thumb_jpeg_at, encode_thumb_jpeg};

/// Errors from loading or transforming an image.
#[derive(Debug, thiserror::Error)]
pub enum DecodeError {
    /// The source could not be read.
    #[error("image i/o: {0}")]
    Io(#[from] std_io::Error),
    /// This decoder cannot handle the supplied format.
    #[error("unsupported image: {0}")]
    Unsupported(&'static str),
    /// An invalid image or a resource limit.
    #[error("invalid image: {0}")]
    Corrupt(String),
    /// A system extension is needed.
    #[error("install {0} to decode this photo")]
    CodecMissing(&'static str),
    /// No usable embedded preview was available.
    #[error("no embedded preview")]
    NoPreview,
}

impl DecodeError {
    pub(crate) fn corrupt(error: &(impl ToString + ?Sized)) -> Self {
        Self::Corrupt(error.to_string())
    }
}

type RgbaBuffer = (Vec<u8>, (u32, u32));

/// Decode operation result.
pub type Result<T> = std::result::Result<T, DecodeError>;

/// Requested pixel dimensions.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Target {
    /// Fit within the stated long edge.
    LongEdge(u32),
    /// Use the original available resolution.
    Full,
}

/// Origin of the decoded pixels.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PixelSource {
    /// A camera preview in a RAW container.
    EmbeddedPreview,
    /// A small camera thumbnail.
    EmbeddedThumbnail,
    /// A standalone raster.
    Raster,
    /// A developed RAW image.
    RawDevelop,
    /// A frame decoded by Windows Imaging Component.
    Wic,
}

/// Whether further RAW processing can improve a product.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DecodeQuality {
    /// Sufficient for its requested product.
    Final,
    /// A small preview shown while full RAW data can be developed.
    Provisional,
}

/// Oriented, premultiplied sRGB image.
#[derive(Clone, Debug)]
pub struct DecodedImage {
    /// Output width.
    pub width: u32,
    /// Output height.
    pub height: u32,
    /// Four bytes per pixel in RGBA order.
    pub pixels: Vec<u8>,
    /// Decoder used.
    pub source: PixelSource,
    /// Oriented dimensions before product resizing.
    pub source_dims: (u32, u32),
    /// Whether the request can benefit from a follow-up RAW develop.
    pub quality: DecodeQuality,
}

impl DecodedImage {
    /// Byte size used for image cache accounting.
    pub fn byte_len(&self) -> usize {
        self.pixels.len()
    }

    /// Whether the requested product was served at final quality.
    pub const fn is_final(&self) -> bool {
        matches!(self.quality, DecodeQuality::Final)
    }
}

/// RAW preview fallback options.
#[derive(Clone, Copy, Debug)]
pub struct DecodeOptions {
    /// Permit a full RAW decode when previews are missing or insufficient.
    pub allow_raw_develop: bool,
    /// Fraction of the requested edge considered adequate for a preview.
    pub min_preview_ratio: f32,
}

impl Default for DecodeOptions {
    fn default() -> Self {
        Self {
            allow_raw_develop: true,
            min_preview_ratio: 0.9,
        }
    }
}

pub(crate) fn rgba_len(width: u32, height: u32) -> Result<usize> {
    let pixels = u64::from(width) * u64::from(height);
    if pixels == 0 || pixels > 128 * 1024 * 1024 {
        return Err(DecodeError::Corrupt("pixel count exceeds limits".into()));
    }
    usize::try_from(pixels * 4)
        .map_err(|_| DecodeError::Corrupt("image exceeds address space".into()))
}
