//! Bounded ISO base media boxes used by Canon CR3.

use std::ops::Range;

use super::{Candidate, EmbeddedPreviews, PreviewKind, big32};
use crate::{DecodeError, Result, io::RangeFile};

#[derive(Clone, Debug)]
struct BoxSpan {
    tag: [u8; 4],
    payload: Range<u64>,
}

pub(super) fn locate(file: &RangeFile) -> Result<(EmbeddedPreviews, Vec<Candidate>)> {
    let root = boxes(file, 0..file.len)?;
    let movie = root.iter().find(|span| span.tag == *b"moov");
    let mut candidates = Vec::new();
    if let Some(movie) = movie
        && let Some(track) = children(file, movie, b"trak")?
        && let Some(media) = children(file, &track, b"mdia")?
        && let Some(info) = children(file, &media, b"minf")?
        && let Some(table) = children(file, &info, b"stbl")?
        && let Some(candidate) = jpeg_track(file, &table)?
    {
        candidates.push(candidate);
    }
    let scan = discover(file, &root)?;
    for node in &scan {
        if matches!(&node.tag, b"uuid" | b"PRVW" | b"THMB")
            && let Some(preview) = canon_preview(file, node)?
        {
            candidates.push(preview);
        }
    }
    let mut previews = EmbeddedPreviews::default();
    if let Some(bytes) = read_tiff(file, &scan, b"CMT1")? {
        previews.orientation = crate::exif::raw_exif(bytes)
            .as_ref()
            .and_then(crate::exif::orientation);
    }
    Ok((previews, candidates))
}

pub(crate) fn tiff_blocks(file: &RangeFile) -> Result<Vec<Vec<u8>>> {
    let root = boxes(file, 0..file.len)?;
    let scan = discover(file, &root)?;
    let mut blocks = Vec::new();
    for tag in [b"CMT1", b"CMT2"] {
        if let Some(block) = read_tiff(file, &scan, tag)? {
            blocks.push(block);
        }
    }
    Ok(blocks)
}

fn read_tiff(file: &RangeFile, spans: &[BoxSpan], tag: &[u8; 4]) -> Result<Option<Vec<u8>>> {
    spans
        .iter()
        .find(|span| span.tag == *tag)
        .map(|span| {
            file.read(
                span.payload.start,
                (span.payload.end - span.payload.start).min(512 * 1024),
            )
        })
        .transpose()
}

fn discover(file: &RangeFile, root: &[BoxSpan]) -> Result<Vec<BoxSpan>> {
    let mut scan = root.to_vec();
    let mut index = 0;
    while let Some(span) = scan.get(index) {
        if scan.len() > 2048 {
            return Err(invalid("too many canon boxes"));
        }
        match &span.tag {
            b"moov" => scan.extend(boxes(file, span.payload.clone())?),
            b"uuid" => {
                if let Ok(nested) = boxes(file, span.payload.clone()) {
                    scan.extend(nested);
                }
            }
            _ => {}
        }
        index += 1;
    }
    Ok(scan)
}

fn jpeg_track(file: &RangeFile, table: &BoxSpan) -> Result<Option<Candidate>> {
    let table = boxes(file, table.payload.clone())?;
    let size = table.iter().find(|child| child.tag == *b"stsz");
    let chunk = table
        .iter()
        .find(|child| matches!(&child.tag, b"stco" | b"co64"));
    let Some((size, chunk)) = size.zip(chunk) else {
        return Ok(None);
    };
    let sizes = file.read(
        size.payload.start,
        (size.payload.end - size.payload.start).min(16),
    )?;
    let Some(count) = big32(&sizes, 8) else {
        return Ok(None);
    };
    if count == 0 {
        return Ok(None);
    }
    let len = big32(&sizes, 4)
        .filter(|&size| size != 0)
        .or_else(|| big32(&sizes, 12));
    let offsets = file.read(
        chunk.payload.start,
        (chunk.payload.end - chunk.payload.start).min(16),
    )?;
    if big32(&offsets, 4).unwrap_or_default() == 0 {
        return Ok(None);
    }
    let offset = if chunk.tag == *b"co64" {
        offsets
            .get(8..16)
            .and_then(|bytes| bytes.try_into().ok())
            .map(u64::from_be_bytes)
    } else {
        big32(&offsets, 8).map(u64::from)
    };
    Ok(offset
        .zip(len)
        .map(|(offset, len)| (offset, u64::from(len), PreviewKind::Preview)))
}

fn canon_preview(file: &RangeFile, span: &BoxSpan) -> Result<Option<Candidate>> {
    let start = span.payload.start;
    let payload = file.read(start, (span.payload.end - start).min(256))?;
    let Some(offset) = payload
        .windows(3)
        .position(|bytes| bytes == b"\xff\xd8\xff")
    else {
        return Ok(None);
    };
    let kind = if span.tag == *b"THMB" || payload[..offset].windows(4).any(|bytes| bytes == b"THMB")
    {
        PreviewKind::Thumbnail
    } else if span.tag == *b"PRVW" || payload[..offset].windows(4).any(|bytes| bytes == b"PRVW") {
        PreviewKind::Preview
    } else {
        return Ok(None);
    };
    let jpeg = start + offset as u64;
    let max_len = span.payload.end - jpeg;
    let len = offset
        .checked_sub(4)
        .and_then(|at| big32(&payload, at))
        .map(u64::from)
        .filter(|&len| len > 4 && len <= max_len)
        .unwrap_or(max_len);
    Ok(Some((jpeg, len, kind)))
}

fn children(file: &RangeFile, parent: &BoxSpan, kind: &[u8; 4]) -> Result<Option<BoxSpan>> {
    Ok(boxes(file, parent.payload.clone())?
        .into_iter()
        .find(|span| span.tag == *kind))
}

fn boxes(file: &RangeFile, range: Range<u64>) -> Result<Vec<BoxSpan>> {
    let mut spans = Vec::new();
    let mut at = range.start;
    while at < range.end {
        if spans.len() >= 1024 || range.end - at < 8 {
            return Err(invalid("invalid or excessive iso boxes"));
        }
        let mut header = [0; 8];
        file.read_exact_at(at, &mut header)?;
        let tag = [header[4], header[5], header[6], header[7]];
        let mut header_size = 8;
        let size = match big32(&header, 0).unwrap_or_default() {
            0 => range.end - at,
            1 => {
                if range.end - at < 16 {
                    return Err(invalid("truncated iso large size"));
                }
                file.read_exact_at(at + 8, &mut header)?;
                header_size += 8;
                u64::from_be_bytes(header)
            }
            len => u64::from(len),
        };
        if tag == *b"uuid" {
            header_size += 16;
        }
        let end = at
            .checked_add(size)
            .filter(|&end| end <= range.end && size >= header_size)
            .ok_or_else(|| invalid("iso box exceeds its parent"))?;
        spans.push(BoxSpan {
            tag,
            payload: at + header_size..end,
        });
        at = end;
    }
    Ok(spans)
}

fn invalid(message: &str) -> DecodeError {
    DecodeError::Corrupt(message.into())
}
