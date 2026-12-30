//! TIFF-family directory walking and embedded JPEG ranges.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};

use super::{Candidate, EmbeddedPreviews, PreviewKind};
use crate::{DecodeError, Result, io::RangeFile};

#[derive(Clone, Copy)]
enum Order {
    Little,
    Big,
}

impl Order {
    fn short(self, bytes: &[u8]) -> Option<u16> {
        let bytes = bytes.get(..2)?.try_into().ok()?;
        Some(match self {
            Self::Little => u16::from_le_bytes(bytes),
            Self::Big => u16::from_be_bytes(bytes),
        })
    }

    fn long(self, bytes: &[u8]) -> Option<u32> {
        let bytes = bytes.get(..4)?.try_into().ok()?;
        Some(match self {
            Self::Little => u32::from_le_bytes(bytes),
            Self::Big => u32::from_be_bytes(bytes),
        })
    }
}

pub(super) fn locate(
    file: &RangeFile,
    header: &[u8],
) -> Result<(EmbeddedPreviews, Vec<Candidate>)> {
    let order = match header.get(..4) {
        Some(b"II*\0" | b"IIU\0") => Order::Little,
        Some(b"MM\0*") => Order::Big,
        _ => return Err(invalid("unrecognized tiff header")),
    };
    let rw2 = header.starts_with(b"IIU\0");
    let offset = header
        .get(4..)
        .and_then(|bytes| order.long(bytes))
        .ok_or_else(|| invalid("truncated first ifd offset"))?;
    let mut todo = vec![(offset, 0)];
    let mut seen = HashSet::new();
    let mut previews = EmbeddedPreviews::default();
    let mut ranges = Vec::new();
    while let Some((offset, depth)) = todo.pop() {
        if offset == 0 {
            continue;
        }
        if depth > 16 || !seen.insert(offset) || seen.len() > 64 {
            return Err(invalid("tiff directory depth, count or cycle limit"));
        }
        let at = u64::from(offset);
        let count = order
            .short(&read(file, header, at, 2)?)
            .filter(|&count| count <= 4096)
            .ok_or_else(|| invalid("invalid ifd entry count"))?;
        let table = read(file, header, at + 2, u64::from(count) * 12 + 4)?;
        let mut fields = BTreeMap::new();
        for field in table[..usize::from(count) * 12].as_chunks::<12>().0 {
            let Some(tag) = order.short(field) else {
                continue;
            };
            if matches!(
                tag,
                0x002e
                    | 0x00fe
                    | 0x0100
                    | 0x0101
                    | 0x0103
                    | 0x0111
                    | 0x0112
                    | 0x0117
                    | 0x014a
                    | 0x0201
                    | 0x0202
                    | 0x8769
            ) {
                fields.entry(tag).or_insert(field);
            }
        }
        let value = |tag| {
            fields
                .get(&tag)
                .and_then(|&field| first_value(order, field))
        };
        if seen.len() == 1 {
            previews.orientation = value(0x0112)
                .and_then(|value| u16::try_from(value).ok())
                .filter(|value| (1..=8).contains(value));
        }
        if value(0x00fe).unwrap_or_default() & 1 == 0
            && let Some((width, height)) = value(0x0100).zip(value(0x0101))
        {
            let size = u64::from(width) * u64::from(height);
            if width > 0
                && height > 0
                && previews
                    .dimensions
                    .is_none_or(|(w, h)| size > u64::from(w) * u64::from(h))
            {
                previews.dimensions = Some((width, height));
            }
        }
        if let Some((offset, len)) = value(0x0201).zip(value(0x0202)) {
            ranges.push((u64::from(offset), u64::from(len), PreviewKind::Preview));
        }
        if matches!(value(0x0103), Some(6 | 7))
            && value(0x00fe).is_some_and(|kind| kind & 1 != 0)
            && let Some((offset, len)) = value(0x0111).zip(value(0x0117))
        {
            ranges.push((u64::from(offset), u64::from(len), PreviewKind::Preview));
        }
        if rw2
            && let Some(field) = fields.get(&0x002e)
            && let Some((len, offset)) = order.long(&field[4..]).zip(order.long(&field[8..]))
        {
            ranges.push((u64::from(offset), u64::from(len), PreviewKind::Preview));
        }
        let next = order
            .long(&table[usize::from(count) * 12..])
            .ok_or_else(|| invalid("truncated ifd chain"))?;
        todo.push((next, depth));
        if let Some(offset) = value(0x8769) {
            todo.push((offset, depth + 1));
        }
        if let Some(&field) = fields.get(&0x014a) {
            let count = order
                .long(&field[4..])
                .filter(|&count| count <= 32)
                .ok_or_else(|| invalid("invalid subifd count"))?;
            if count == 1 {
                if let Some(offset) = first_value(order, field) {
                    todo.push((offset, depth + 1));
                }
            } else if count > 1 {
                let offset = order
                    .long(&field[8..])
                    .ok_or_else(|| invalid("missing subifd offset"))?;
                let entries = read(file, header, u64::from(offset), u64::from(count) * 4)?;
                for entry in entries.as_chunks::<4>().0 {
                    if let Some(offset) = order.long(entry) {
                        todo.push((offset, depth + 1));
                    }
                }
            }
        }
    }
    Ok((previews, ranges))
}

fn first_value(order: Order, field: &[u8]) -> Option<u32> {
    if order.long(field.get(4..)?)? != 1 {
        return None;
    }
    match order.short(field.get(2..)?)? {
        3 => order.short(field.get(8..)?).map(u32::from),
        4 | 13 => order.long(field.get(8..)?),
        _ => None,
    }
}

fn read<'a>(file: &RangeFile, header: &'a [u8], offset: u64, len: u64) -> Result<Cow<'a, [u8]>> {
    if let Some(end) = offset
        .checked_add(len)
        .filter(|&end| end <= header.len() as u64)
    {
        Ok(Cow::Borrowed(&header[offset as usize..end as usize]))
    } else {
        file.read(offset, len).map(Cow::Owned)
    }
}

fn invalid(message: &str) -> DecodeError {
    DecodeError::Corrupt(message.into())
}
