//! Bounded EXIF reads shared by preview and metadata jobs.

use std::{io::Cursor, path::Path};

use cullr_core::{CaptureTime, ExifSummary, ExposureTime, FileFormat, RawKind};
use exif::{Exif, In, Reader, Tag, Value};

use crate::{Result, embedded, io::RangeFile, sniff};

const EXIF_LIMIT: u64 = 512 * 1024;

/// Reads a compact EXIF summary from the source or its embedded preview.
pub fn read_exif(path: &Path, format: FileFormat) -> Result<Option<ExifSummary>> {
    let file = RangeFile::open(path)?;
    let header = file.header()?;
    let format = sniff::format(&header, format);
    let previews = if format.is_raw() {
        embedded::locate(&file, &header, format).ok()
    } else {
        None
    };
    let largest = previews.as_ref().and_then(|previews| {
        previews
            .jpegs
            .iter()
            .max_by_key(|jpeg| jpeg.width.max(jpeg.height))
    });
    let inferred = previews
        .as_ref()
        .and_then(|previews| previews.dimensions)
        .or_else(|| largest.map(|jpeg| (jpeg.width, jpeg.height)))
        .or_else(|| {
            if format == FileFormat::Jpeg {
                embedded::jpeg_dimensions(&file, 0, file.len.min(EXIF_LIMIT)).ok()
            } else {
                None
            }
        });
    let data = match format {
        FileFormat::Raw(RawKind::Cr3) => embedded::cr3::tiff_blocks(&file)?
            .into_iter()
            .filter_map(raw_exif)
            .collect::<Vec<_>>(),
        FileFormat::Raw(RawKind::Raf) => {
            let bytes = largest
                .map(|jpeg| file.read(jpeg.offset, jpeg.len.min(EXIF_LIMIT)))
                .transpose()?;
            bytes
                .as_deref()
                .and_then(container_exif)
                .into_iter()
                .collect()
        }
        FileFormat::Bmp => Vec::new(),
        _ => {
            let bytes = file.read(0, file.len.min(EXIF_LIMIT))?;
            container_exif(&bytes).into_iter().collect()
        }
    };
    if data.is_empty() && inferred.is_none() {
        return Ok(None);
    }
    let mut summary = summarize(&data);
    if let Some(dimensions) = inferred.filter(|_| format.is_raw() || summary.dimensions == (0, 0)) {
        summary.dimensions = dimensions;
    }
    Ok(Some(summary))
}

pub(crate) fn container_exif(bytes: &[u8]) -> Option<Exif> {
    Reader::new()
        .read_from_container(&mut Cursor::new(bytes))
        .ok()
}

pub(crate) fn raw_exif(bytes: Vec<u8>) -> Option<Exif> {
    Reader::new().read_raw(bytes).ok()
}

pub(crate) fn orientation(exif: &Exif) -> Option<u16> {
    let raw = exif
        .get_field(Tag::Orientation, In::PRIMARY)?
        .value
        .get_uint(0)?;
    u16::try_from(raw)
        .ok()
        .filter(|value| (1..=8).contains(value))
}

pub(crate) fn adobe_rgb(exif: &Exif) -> bool {
    exif.get_field(Tag::InteroperabilityIndex, In::PRIMARY)
        .and_then(|field| ascii(&field.value))
        == Some("R03")
}

pub(crate) fn path_orientation(file: &RangeFile, format: FileFormat) -> Option<u16> {
    if format == FileFormat::Raw(RawKind::Cr3) {
        embedded::cr3::tiff_blocks(file)
            .ok()?
            .into_iter()
            .filter_map(raw_exif)
            .find_map(|exif| orientation(&exif))
    } else {
        let bytes = file.read(0, file.len.min(EXIF_LIMIT)).ok()?;
        container_exif(&bytes).as_ref().and_then(orientation)
    }
}

fn summarize(exifs: &[Exif]) -> ExifSummary {
    let find = |tag| {
        exifs
            .iter()
            .find_map(|exif| exif.get_field(tag, In::PRIMARY))
            .map(|field| &field.value)
    };
    let uint = |tag| find(tag).and_then(|value| value.get_uint(0));
    let text = |tag| find(tag).and_then(ascii);
    let rational = |tag| {
        if let Value::Rational(values) = find(tag)? {
            let rational = values.first()?;
            (rational.denom != 0).then_some((rational.num, rational.denom))
        } else {
            None
        }
    };
    let decimal = |tag| rational(tag).map(|(num, den)| (f64::from(num) / f64::from(den)) as f32);
    let make = text(Tag::Make);
    let model = text(Tag::Model).map(|model| {
        make.and_then(|make| {
            let prefix = model.get(..make.len())?;
            if prefix.eq_ignore_ascii_case(make) {
                model
                    .get(make.len()..)?
                    .strip_prefix(' ')
                    .map(str::trim_start)
            } else {
                None
            }
        })
        .filter(|model| !model.is_empty())
        .unwrap_or(model)
    });
    let width = uint(Tag::PixelXDimension)
        .or_else(|| uint(Tag::ImageWidth))
        .unwrap_or_default();
    let height = uint(Tag::PixelYDimension)
        .or_else(|| uint(Tag::ImageLength))
        .unwrap_or_default();
    ExifSummary {
        dimensions: (width, height),
        make: make.map(str::to_owned),
        model: model.map(str::to_owned),
        lens: text(Tag::LensModel)
            .or_else(|| text(Tag::LensMake))
            .map(str::to_owned),
        focal_length_mm: decimal(Tag::FocalLength),
        aperture: decimal(Tag::FNumber),
        exposure: rational(Tag::ExposureTime).map(|(num, den)| ExposureTime { num, den }),
        iso: uint(Tag::PhotographicSensitivity).or_else(|| uint(Tag::ISOSpeed)),
        capture_time: text(Tag::DateTimeOriginal)
            .and_then(|date| CaptureTime::parse(date, text(Tag::SubSecTimeOriginal))),
    }
}

fn ascii(value: &Value) -> Option<&str> {
    let Value::Ascii(values) = value else {
        return None;
    };
    std::str::from_utf8(values.first()?)
        .ok()
        .map(str::trim)
        .filter(|text| !text.is_empty())
}
