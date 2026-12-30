//! Windows Imaging Component adapter for HEIF and AVIF.
//!
//! WIC output is assumed upright when the frame exposes no EXIF orientation.

#![allow(unsafe_code)]

use std::{os::windows::ffi::OsStrExt, path::Path, ptr::null};

use cullr_core::FileFormat;
use windows::{
    Win32::{
        Foundation::{
            GENERIC_READ, WINCODEC_ERR_COMPONENTNOTFOUND, WINCODEC_ERR_UNKNOWNIMAGEFORMAT,
        },
        Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_WICPixelFormat32bppRGBA, IWICBitmapFrameDecode,
            IWICBitmapSource, IWICColorContext, IWICImagingFactory, WICBitmapDitherTypeNone,
            WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom, WICColorContextProfile,
            WICDecodeMetadataCacheOnDemand,
        },
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize,
            StructuredStorage::{PROPVARIANT, PropVariantClear, PropVariantToUInt16},
        },
    },
    core::{Interface, PCWSTR, w},
};

use crate::{DecodeError, Result, Target, pipeline::Frame, resize, rgba_len};

struct Apartment;

impl Apartment {
    fn enter() -> windows::core::Result<Self> {
        // SAFETY: Called once per thread with a null reserved pointer.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: Each successful initialization is balanced on its original thread.
        unsafe { CoUninitialize() };
    }
}

thread_local! {
    static APARTMENT: windows::core::Result<Apartment> = Apartment::enter();
}

pub(crate) fn decode(path: &Path, format: FileFormat, target: Target) -> Result<Frame> {
    APARTMENT.with(|apartment| {
        apartment
            .as_ref()
            .map_err(|error| DecodeError::Corrupt(format!("wic com initialization: {error}")))?;
        let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
        if wide[..wide.len() - 1].contains(&0) {
            return Err(DecodeError::Corrupt(
                "path contains a null character".into(),
            ));
        }
        // SAFETY: The COM apartment is active and the factory CLSID is valid.
        let factory: IWICImagingFactory =
            unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
                .map_err(|error| map_error(format, &error))?;
        // SAFETY: The UTF-16 buffer is NUL terminated and lives through this call.
        let decoder = unsafe {
            factory.CreateDecoderFromFilename(
                PCWSTR(wide.as_ptr()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
        }
        .map_err(|error| map_error(format, &error))?;
        // SAFETY: The decoder is initialized and validates frame zero.
        let frame = unsafe { decoder.GetFrame(0) }.map_err(|error| map_error(format, &error))?;
        convert(&factory, &frame, target).map_err(|error| match error {
            WicError::Codec(error) => map_error(format, &error),
            WicError::Decode(error) => error,
        })
    })
}

enum WicError {
    Codec(windows::core::Error),
    Decode(DecodeError),
}

impl From<windows::core::Error> for WicError {
    fn from(value: windows::core::Error) -> Self {
        Self::Codec(value)
    }
}

impl From<DecodeError> for WicError {
    fn from(value: DecodeError) -> Self {
        Self::Decode(value)
    }
}

fn convert(
    factory: &IWICImagingFactory,
    frame: &IWICBitmapFrameDecode,
    target: Target,
) -> std::result::Result<Frame, WicError> {
    let (mut width, mut height) = (0, 0);
    // SAFETY: Frame and output pointers are live for this call.
    unsafe { frame.GetSize(&mut width, &mut height)? };
    let source_dims = (width, height);
    rgba_len(width, height)?;
    let dims = resize::fit(source_dims, target);
    let source: IWICBitmapSource = if dims == source_dims {
        frame.cast()?
    } else {
        // SAFETY: The factory is live and the source frame remains valid during initialization.
        let scaler = unsafe {
            let scaler = factory.CreateBitmapScaler()?;
            scaler.Initialize(frame, dims.0, dims.1, WICBitmapInterpolationModeFant)?;
            scaler
        };
        scaler.cast()?
    };
    let mut pixels = vec![0; rgba_len(dims.0, dims.1)?];
    // SAFETY: The source is live, and the output buffer has the checked size and stride.
    unsafe {
        let converter = factory.CreateFormatConverter()?;
        converter.Initialize(
            &source,
            &GUID_WICPixelFormat32bppRGBA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        converter.CopyPixels(null(), dims.0 * 4, &mut pixels)?;
    }
    Ok(Frame {
        pixels,
        dims,
        source_dims,
        orientation: orientation(frame).unwrap_or(1),
        icc: profile(factory, frame),
        adobe_rgb: false,
    })
}

fn orientation(frame: &IWICBitmapFrameDecode) -> Option<u16> {
    let mut value = PROPVARIANT::default();
    // SAFETY: The output is an initialized empty variant. It is cleared even on failure.
    let result = unsafe {
        let reader = frame.GetMetadataQueryReader().ok()?;
        let queried = reader.GetMetadataByName(w!("System.Photo.Orientation"), &mut value);
        let result = queried.and_then(|()| PropVariantToUInt16(&value));
        let _ = PropVariantClear(&mut value);
        result
    };
    result.ok().filter(|value| (1..=8).contains(value))
}

fn profile(factory: &IWICImagingFactory, frame: &IWICBitmapFrameDecode) -> Option<Vec<u8>> {
    let mut count = 0;
    // SAFETY: An empty slice requests the count; the count output is initialized and writable.
    unsafe { frame.GetColorContexts(&mut [], &mut count).ok()? };
    if !(1..=8).contains(&count) {
        return None;
    }
    let mut contexts = Vec::<Option<IWICColorContext>>::with_capacity(count as usize);
    // SAFETY: Each context is initialized by this factory. WIC receives the exact slice length.
    unsafe {
        for _ in 0..count {
            contexts.push(Some(factory.CreateColorContext().ok()?));
        }
        frame.GetColorContexts(&mut contexts, &mut count).ok()?;
    }
    for context in contexts.into_iter().flatten() {
        let mut size = 0;
        // SAFETY: The context and output pointers are valid; an empty buffer requests the size.
        let bytes = unsafe {
            if context.GetType().ok()? != WICColorContextProfile {
                continue;
            }
            context.GetProfileBytes(&mut [], &mut size).ok()?;
            if !(1..=4 * 1024 * 1024).contains(&size) {
                continue;
            }
            let mut bytes = vec![0; size as usize];
            context.GetProfileBytes(&mut bytes, &mut size).ok()?;
            bytes.truncate(size as usize);
            bytes
        };
        return Some(bytes);
    }
    None
}

fn map_error(format: FileFormat, error: &windows::core::Error) -> DecodeError {
    if matches!(
        error.code(),
        WINCODEC_ERR_COMPONENTNOTFOUND | WINCODEC_ERR_UNKNOWNIMAGEFORMAT
    ) {
        let extensions = if format == FileFormat::Avif {
            "AV1 Video Extension"
        } else {
            "HEIF Image Extensions / HEVC Video Extensions"
        };
        DecodeError::CodecMissing(extensions)
    } else {
        DecodeError::Corrupt(format!("wic: {error}"))
    }
}
