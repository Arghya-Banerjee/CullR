//! JPEG dimension probing limited to an embedded stream's byte range.

use crate::io::{HEADER_BYTES, RangeFile};
use crate::{DecodeError, Result};

pub(crate) fn dimensions(file: &RangeFile, offset: u64, len: u64) -> Result<(u32, u32)> {
    file.validate_range(offset, len)?;
    let prefix = file.read(offset, len.min(HEADER_BYTES))?;
    let read = |from: u64, buffer: &mut [u8]| {
        let end = from
            .checked_add(buffer.len() as u64)
            .filter(|&end| end <= len)
            .ok_or_else(|| DecodeError::Corrupt("jpeg header outside preview range".into()))?;
        if end <= prefix.len() as u64 {
            buffer.copy_from_slice(&prefix[from as usize..end as usize]);
            Ok(())
        } else {
            file.read_exact_at(
                offset
                    .checked_add(from)
                    .ok_or_else(|| DecodeError::Corrupt("jpeg offset overflow".into()))?,
                buffer,
            )
        }
    };
    markers(read)
}

fn markers(mut read: impl FnMut(u64, &mut [u8]) -> Result<()>) -> Result<(u32, u32)> {
    let mut soi = [0; 2];
    read(0, &mut soi)?;
    if soi != [0xff, 0xd8] {
        return Err(DecodeError::Corrupt("missing jpeg start marker".into()));
    }
    let mut position = 2;
    for _ in 0..512 {
        let mut marker = [0; 2];
        read(position, &mut marker)?;
        if marker[0] != 0xff {
            break;
        }
        if marker[1] == 0xff {
            position += 1;
            continue;
        }
        if matches!(marker[1], 0xda | 0xd9 | 0x00) {
            break;
        }
        let mut bytes = [0; 2];
        read(position + 2, &mut bytes)?;
        let segment = u64::from(u16::from_be_bytes(bytes));
        if segment < 2 {
            break;
        }
        if matches!(marker[1], 0xc0..=0xc2) && segment >= 7 {
            let mut dimensions = [0; 5];
            read(position + 4, &mut dimensions)?;
            let height = u32::from(u16::from_be_bytes([dimensions[1], dimensions[2]]));
            let width = u32::from(u16::from_be_bytes([dimensions[3], dimensions[4]]));
            if width > 0 && height > 0 {
                return Ok((width, height));
            }
            break;
        }
        position += 2 + segment;
    }
    Err(DecodeError::Corrupt("jpeg dimensions unavailable".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probes_baseline_and_progressive_headers() {
        for sof in [0xc0, 0xc2] {
            let data = [0xff, 0xd8, 0xff, sof, 0, 7, 8, 0, 8, 0, 16];
            let dimensions = markers(|at, buffer| {
                let at = usize::try_from(at).unwrap();
                buffer.copy_from_slice(&data[at..at + buffer.len()]);
                Ok(())
            });
            assert_eq!(dimensions.unwrap(), (16, 8));
        }
    }

    #[test]
    fn rejects_a_valid_header_in_a_preview_that_extends_past_eof() {
        use std::io::Write;

        let mut source = tempfile::NamedTempFile::new().unwrap();
        let header = [0xff, 0xd8, 0xff, 0xc0, 0, 7, 8, 0, 8, 0, 16];
        source.write_all(&header).unwrap();
        source.as_file().set_len(HEADER_BYTES).unwrap();
        let file = RangeFile::open(source.path()).unwrap();

        assert_eq!(dimensions(&file, 0, HEADER_BYTES).unwrap(), (16, 8));
        assert!(matches!(
            dimensions(&file, 0, HEADER_BYTES + 1),
            Err(DecodeError::Corrupt(_))
        ));
    }
}
